# 04 · Plan: make the Rust app identical to the old app

**What this file is.** The ordered list of tasks that bring every one of the 143 screens of the Rust app to the layout and
behaviour of the old Electron app. Each task says *what* is wrong (with the evidence), *what the result must look like*
(the old picture plus the written spec), *how to do it step by step* (files and functions), *which test proves it* and
*which command shows it*. Nothing here has been implemented. Read `05-method-and-not-verified.md` for what was tested,
what was assumed and what is still open.

## 0 · Rules for whoever implements this

1. **The old app is the specification.** Order of authority: (1) the old picture `docs/old_screenshot/<id>.<theme>.png`;
   (2) the old component source, read with `git show 6f1119d1:<path>` (the "`$TS` source" column of every table);
   (3) the design file `docs/design/v2/sharex-design.html`, whose CSS rules are copied verbatim, with line numbers, into
   `spec/design-kit-rules.md`. Never take a value from the current Rust code or from a Rust picture.
2. **No substitute approach without the owner's word.** If a step cannot be done as written, or a Rust-only thing must stay
   (a macOS-only row, a different window size), stop and ask. These points are collected in §P-6 as decisions D1-D9; every
   task that depends on one says so. Until the owner answers, the task is blocked, not done "another way".
3. **Only what a screen in this plan needs.** A kit widget is added only because a listed screen needs it; existing callers
   that are not in this plan are not touched; no refactor, no new feature, no clean-up.
4. **Tests prove behaviour from the spec.** A test asserts what the old picture / `$TS` source / design CSS says (a block
   exists, its order, size, alignment, a click does X), never what the Rust code happens to do. Write the test first,
   run it and keep the red output, then implement, then the green output. Never change a test or an expected value to make
   it pass. A test that does not fail when the feature is broken is not accepted.
5. **Project rules** (`CLAUDE.md`): comment every step of the code you write (`docs/convention.md` §7.1); no `if`/`match`
   decisions inside drawing code (one `render_*` call per arm); Conventional Commits with `Refs: <card>` and **no**
   `Co-Authored-By`; update `apps/desktop/tests/e2e/E2E-REPORT.md` whenever an E2E or visual case is added, changed or
   re-run; finish a card with `cargo xtask ci` and `cargo xtask trace --card <id>` green. Card ids: `UI-<step>`
   (`UI-K-1`, `UI-S-04` …) unless the owner names others. Test ids: `UI-<step>-<nn>` with `/// Covers: [UI-<step>-<nn>]`.
6. **Evidence is command output.** For each task the report shows: the failing run, the passing run, the
   `cargo xtask parity` row of each id (§0.2), and the NOT VERIFIED list with the exact command for the owner.

### 0.1 Task card layout (every card below uses it)

| Field | Meaning |
|---|---|
| **Task** | one sentence: what is delivered |
| **Evidence** | what was seen and where (`evidence/<id>.<theme>.jpg`, `02-differences.md` row, command output) |
| **Expected result** | what the finished screen must be, from the spec (old picture, `$TS` source, design CSS rule) |
| **Steps** | numbered, in order, with files and functions |
| **Tests** | behaviour tests from the spec, written first |
| **Verify** | the commands to run |
| **Done when** | the measurable end condition |

### 0.2 Definition of done for a screen (applies to every S-step)

1. `cargo xtask e2e --suite layout_parity` captures the screen at the **old picture's size**, both themes, in the same state
   as the old picture (§P-3).
2. `cargo xtask parity` reports `size ok` and `layout ok` for both themes of that id (boundary recall and precision ≥ 90 %,
   rows within 6 px, no unpaired row). **Caveat:** these thresholds only compare block boundaries, not icons, colours or
   text; so (3) and (4) are required as well. Do not lower the thresholds.
3. The screen's behaviour test (named in its step) passes.
4. The owner looks at `evidence`-style side-by-side images (`target/parity/sheet.html`) of both themes and signs the id
   (S-13). The tool never signs.

---

## P · Prerequisites (do first; without them a screen cannot be measured honestly)

### P-1 · Use `docs/old_screenshot` as the reference, and read the scale from the capture

| | |
|---|---|
| **Task** | `cargo xtask parity` compares against `docs/old_screenshot/`, and every Rust capture states its own display scale. |
| **Evidence** | 132 of the 286 files in `docs/old_screenshot/` differ from the pinned git baselines `6f1119d1:apps/desktop/e2e/visual/mac/*` (example: `s-cap-02` is 300×200 in the folder, 400×300 in the baseline). `xtask/src/parity.rs` extracts the pinned set unless a file already exists in `target/parity/electron/`; in this review I copied the folder there by hand (`05` §1). The tool guessed scale 2 for 4 states on this 1× Mac (`s-cap-03`, `s-tool-02`, `s-tool-07`, `s-tool-12`: "size differs" only because of that guess). |
| **Expected result** | `cargo xtask parity` on a clean `target/` reads `docs/old_screenshot/<id>.<theme>.png`; the scale is the value written by the capture, never inferred from the picture size. |
| **Steps** | 1. `xtask/src/parity.rs`: add `--reference <dir>` (default `docs/old_screenshot`); load `<dir>/<id>.<theme>.png`; keep the git extraction only behind `--reference pinned`. 2. `apps/desktop/tests/e2e/layout_parity.rs`: it already writes `scale` into the sidecar json (`target/parity/rust/<id>.<theme>.json`, field `scale`); make `xtask/src/parity.rs` read it and delete the size-based guess. 3. Add `docs/old_screenshot/README.md`: where the pictures come from (old repo export run, `SHAREX_SCREENSHOT_DIR`), that digits are masked (`000`, `0000-00-00`), that this folder is the truth, and which 132 files differ from the pinned set. |
| **Tests** | `cargo test -p xtask`: (a) with a temp reference dir holding a 100×50 picture, the report's `electron_size` is 100×50 (proves the folder is read); (b) a sidecar with `scale: 1` and a 2× sized picture is reported as a size mismatch, not silently halved (proves the scale is read, not guessed). |
| **Verify** | `cargo test -p xtask`; delete `target/parity` then `cargo xtask parity` and open `target/parity/report.json`: `electron_size` of `s-cap-02` is `300x200`. |
| **Done when** | no manual copying is needed and the four scale-guess states are no longer "size differs" for that reason. |

### P-2 · Reliable window pictures and element crops  (**owner decision D7 first**)

| | |
|---|---|
| **Task** | Every Rust window is captured as the window itself (never wallpaper or another app), and each of the 18 "element" states (a dialog card inside a window) is cropped to the card. |
| **Evidence** | `apps/desktop/src/e2e.rs:168` `window_shot`: "eframe cannot read back an immediate viewport, so the window's content rectangle is cropped out of a real screen capture". On this machine (2 displays) that returned wallpaper or other apps' windows for `s-cap-02`, `s-cap-03`, `s-com-07`, `s-dest-07`, `s-tool-24`, `s-view-01` and — in my first pass — private desktop content. `ui.screenshot` (`crates/control/src/bridge.rs:924`) works for the main viewport only. **Tested alternative (11 windows, `driver/extcap.py`):** list the app's windows with CoreGraphics `CGWindowListCopyWindowInfo` (`driver/winlist.swift`) and capture one window with `screencapture -x -o -l <CGWindowID>`: 10 of 11 windows on top came out right (same size as the window, no wallpaper); it failed for a window placed off-screen (`s-pin-02`: "could not create image from window"). **Not tried:** a window covered by another, ScreenCaptureKit, Linux/Windows. |
| **Expected result** | `app.windowshot` of any window returns that window's pixels at its size; a card-only state returns the card (e.g. `s-ed-03` = 420×312, as the old picture). |
| **Steps** | 1. **Owner decision D7** (below): which capture method may be used. 2. After the decision: add a capture call to `crates/platform` (OS access only through that crate; macOS implementation per D7; other OS keep the current crop). 3. `apps/desktop/src/e2e.rs` `window_shot` calls it; it returns an error (not a picture) when the result is not the window's size. 4. `app.windowshot` gets `crop_to` (an accessibility id); every overlay root already publishes bounds in `ui.inspect` — use them to crop the 18 element states (`s-ed-02..08`, `s-ed-07a`, `s-fx-02`, `s-fx-03`, `s-set-01a`, `s-set-02a-d`, `s-new-02`, `s-cu-01a`, `s-tool-27`; exact list in `driver/states.py`). 5. `crates/e2e-client/src/session.rs`: expose `crop_to`. |
| **Tests** | e2e: `windowshot` of `ruler`, `scrolling-capture`, `remote-storage`, `viewer`, `print-options`, `quick-task-editor` returns a picture of exactly the window's `ui.inspect` size and not (more than 20 % of pixels `b>150, r<120, g>90` = the wallpaper that fooled the first pass); `crop_to: s-ed-03` returns 420×312. Negative: asking for a window that is not on screen returns an error. |
| **Verify** | `cargo xtask e2e --suite layout_parity`, then `python3 docs/plan/v6/ui-parity/driver/run.py` is no longer needed for these states (compare the two pictures once). |
| **Done when** | the states listed in `03-measurements.md` as "element (not measured)" (18) and "not captured" (5: `s-com-04`, `s-com-05`, `s-com-08`, `s-cap-04`, `s-pin-02`) have a picture and a tool verdict (the 3 that need a new opener also need P-5). |

### P-3 · Same state as the old picture (openers and test data)

The old picture shows a specific state; the Rust opener must reach the same state, or `cargo xtask parity` compares two
different screens. Change `rust_open` in `apps/desktop/tests/e2e/layout_parity/states.json` and the matching helper in
`crates/e2e-client`. The "payload" column is what the review's driver already did against the real app (control channel);
port it, do not keep the Python.

| Id | Old state | Rust opener today | Payload that reaches the old state (verified in `driver/`) |
|---|---|---|---|
| `s-set-02` | Task page, task "Capture region", override **on** | override off | `settings.set` task override on, then open Task settings |
| `s-set-02-general` / `-upload` / `-tools` | General ("Upload result"), Upload ("Override upload settings"), Tools page | Notifications / File naming / Image editor | click nav ids `s-set-nav-…` of those pages |
| `s-set-01-theme` | "Follow system theme" checked | unchecked | `settings.set` application.theme.followSystem = true |
| `s-shell-09` | action list `[RectangleRegion, PrintScreen]` | default list | `settings.set` actions toolbar list |
| `s-shell-08`, `s-com-10` | toast "ShareX" / "Unable to find a window with specified window title" | "Capture failed: no window was selected" | raise a notification with that text (`engine.execute` notify) |
| `s-ed-02` | Start Screen dialog open | editor empty state | open the editor start-screen overlay (needs F-11) |
| `s-ed-07a` | Alpha dialog | Brightness | open the Alpha effect dialog |
| `s-fx-01` | no menu open | Add-effect menu open | do not click `+` |
| `s-rec-03` | custom FFmpeg path set, no devices | no path, 5 devices | `settings.set` FFmpeg path, fake devices empty |
| `s-new-03` | step 2 "What to import" | step 1 | click `s-import-next` after choosing a folder (`platform.fake.dialogs.answer {kind:"folder"}`) |
| `s-new-04` | import report with items | not reachable | hand-written folder with `ApplicationConfig.json` + `UploadersConfig.json`, wizard ids `s-import-browse`, `-next`, `-item-*`, `-run` (untick settings/history/workflows/imageeffects) — `driver/states_ext.py` |
| `s-new-06` | FFmpeg-missing prompt | not opened | launch app with the `noffmpeg` fake, start a recording |
| `s-tool-21` | directory indexer window | not opened | `engine.execute tools.indexer.open` |
| `s-dest-02` | OAuth listener | not opened | `settings.set` GoogleDriveOAuth2Info {Client_ID, Client_Secret}, click `s-dest-account-connect-googledrive-googledriveoauth2info` |
| `s-dest-05` | response window of a finished custom-uploader task | not opened | local HTTP server + custom uploader + `jobs.run FileUpload` + `tasks.show_response {task}` |
| `s-dest-07` | remote storage with listing | no account | mock account + `SHAREX_E2E_UPLOAD_SERVER` |
| `s-com-05` | select dialog | `parser-select` opens | F-1 + P-5 hook |
| element states (`s-set-02a-d`, `s-set-01a`, `s-fx-02/03`) | the card only | whole window | `crop_to` (P-2) |

**Digits.** The old pictures mask digits (`000`, `0000-00-00`, `00.00 ms`). Use fixtures that draw the same characters so
the text widths match, or accept that rows containing numbers compare within the 6 px rule (state this in the report).

### P-4 · Window sizes  (decision D1 only for group C)

40 of the 143 screens have a Rust size different from the old picture (`03-measurements.md`, columns "Old size" / "Rust size"). They
fall into four groups. The `$TS` default sizes are read from: `apps/desktop/src/main/dialogs.ts` (`DIALOG_SIZES`, all dialogs),
`apps/desktop/src/main/video-tools-windows.ts` (tool windows), `index.ts` (settings 950×720, hotkey 680×600, destination 1100×760,
custom uploader 1120×760; onboarding, print, downloader, quick-task editor, about, debug log, start screen), `pin-windows.ts`, `pipeline.ts`
(all paths `$TS`, pinned `6f1119d1`). Sizes in `crates/shell/src/kinds.rs` are the Rust side.

**A · Rust differs from the `$TS` default (old picture = `$TS` default): change `kinds.rs`; no decision needed.**

| Kind (screen) | Rust today | `$TS` default = old picture | `$TS` source |
|---|---|---|---|
| `print-options` (`s-com-07`) | 470×360 | 470×420 | `index.ts:951` |
| `onboarding` (`s-new-01`) | 720×560 | 640×560 | `index.ts:204` |
| `pin-startup` (`s-pin-01`) | 560×320 | 560×360 | `pin-windows.ts:73` |
| `image-splitter` (`s-tool-02`) | 680×640 | 680×520 | `video-tools-windows.ts:24` |
| `color-picker` (`s-com-06`) | 790×520 | 790×600 | `video-tools-windows.ts:37` |
| `mouse-highlighter` (`s-tool-25`) | 480×320 | 620×820 | `video-tools-windows.ts:42` (F-10 adds the form) |
| `borderless-window` (`s-tool-22`) | 580×480 | 580×520 | `video-tools-windows.ts:45` |
| file-exists prompt (`s-pipe-04`) | 580×320 | 580×540 | `dialogs.ts` `file-exists` |
| FFmpeg-missing prompt (`s-new-06`) | `downloader` 560×310 | 520×320 (kind `ffmpeg-missing`) | `dialogs.ts` `ffmpeg-missing` (the real downloader stays 560×310, `index.ts:571`) |
| select dialog (`s-com-05`) | `parser-select` 300×238 | 480×360 | `dialogs.ts` `select-box` (F-1) |

**B · Rust equals the `$TS` default; only the old harness forced another size: keep the default, the harness resizes before the shot.**

| Kind (screen) | `$TS` default = Rust | Old picture | `$TS` source |
|---|---|---|---|
| `quick-task-editor` (`s-shell-13`) | 760×640 | 1000×700 | `index.ts:1216` |
| `auto-capture` (`s-cap-05`) | 460×530 | 460×498 | `pipeline.ts:329` |
| `scrolling-capture` (`s-cap-03`) | 900×650 | 900×618 | `index.ts:1081` |
| `destination-settings` / `custom-uploader-settings` | 1100×760 / 1120×760 | 1000×700 / 1000×700 | `index.ts:179,181` |

**C · Not settled by the `$TS` sources read (decision D1; read the named file first, then ask).**

| Kind (screen) | Rust | Old picture | Where to read |
|---|---|---|---|
| `ocr-languages` (`s-new-09`) | 640×480 | 620×560 | `git grep -n "ocr-packs\|ocr-languages" 6f1119d1 -- apps/desktop/src/main` |
| import wizard (`s-new-03`) / import report (`s-new-04`) | 640×520 / 640×700 | 560×464 / 560×648 | `git grep -n "import-wizard\|import-report" 6f1119d1 -- apps/desktop/src/main` |
| recording toolbar (`s-rec-01`) / setup bar (`s-rec-02`) | 420×64 / 800×140 | 420×52 / 860×470 | `recorder-windows.ts:42,55` (200×120 and 480×56 frameless transparent windows: the old picture may include transparent area) |
| actions toolbar strip (`s-shell-09`) | 256×48 | 205×54 | sized to its content in the old app; check `actions-toolbar-window.tsx` |
| quick task menu (`s-shell-12`) | 320×460 | 320×349 | `dialogs.ts` `quick-task` is 320×420 near the cursor; the picture is content-sized |
| toast (`s-shell-08`, `s-com-10`) | 320×96 | 400×68 | `notifications.ts:27,74` opens a 400×300 toast window; the card is 400×68 (owner rule: fixed size, overflow → red notice in the main UI) |
| OAuth listener (`s-dest-02`) | 500×120 | 500×196 | `git grep -n "oauth" 6f1119d1 -- apps/desktop/src/main` |

**D · Element states (a card inside a window):** 18 states, e.g. `s-ed-03` 420×312 vs a 1238×640 editor window. Not a size problem: the Rust
capture must be cropped to the card (P-2).
`s-cap-02` (300×200 vs 400×300) is the fake display size of the fixture (P-3), not a window size.

**Test:** the `kinds.rs` size-table test (exists) gets the group-A rows in the same commit, asserting the `$TS` value (not the Rust value).

### P-5 · Ways to reach states that cannot be reached today

The old harness did the same with a test hook (`$TS apps/desktop/src/main/test-api.ts:38`: "Shows a generic dialog … with a
fixed payload, as a flow that asks would"). Add the Rust equivalents under the control channel (document each in
`docs/control-protocol.md`; test hooks only, no product feature). Verified by grep (`05` §1): nothing in the product
constructs `PromptKind::Select` or `PromptKind::Error`, so the hooks are also the first caller.

| Hook | Opens | Needed by |
|---|---|---|
| `engine.execute prompts.select {title, message, options[{id,label}]}` → `PromptQueue::push(PromptKind::Select(..))` (`crates/shell/src/prompts.rs:518`) | select dialog | `s-com-05` (after F-1) |
| `engine.execute prompts.error {title, message, detail}` → `PromptKind::Error(ErrorWindowRequest)` | error window | `s-com-04` (after F-2) |
| consume `SHAREX_E2E_FAKE_UPDATE` (parsed in `apps/desktop/src/e2e_fakes.rs:28`, **never read**) | update window | `s-com-08` (F-3) |
| consume `SHAREX_E2E_FAKE_CLOCK` (`e2e_fakes.rs:18`, parsed, never read) | fixed time for masked digits | P-3 digits |
| consume `SHAREX_E2E_FAKE_SCROLL` (`e2e_fakes.rs:34`, parsed, never read) | scripted scrolling capture reaching the idle/"Ready" state | `s-cap-03` (Stop click did not leave "Capturing…" in my run) |
| editor button `bb-print` opens Print options (F-4) | print options from the editor | `s-com-07` |
| scroll-border opener | scroll border overlay | `s-cap-04` (the review reached it; keep that path) |
| a way to move a pin window onto the display | pin window on screen | `s-pin-02` (pin opens at (2326,1482), off the 2560×1440 display; NOT VERIFIED on one display, A19) |

The stale `#[ignore = "R9-13 … not built"]` message at `apps/desktop/tests/e2e/editor_start_and_dialogs.rs:649` says
Print options are not built; they are (A3). Re-enable that test when F-4 is done.

### P-6 · Owner decisions (answer before the matching task)

| # | Decision | Recommended | Blocks |
|---|---|---|---|
| D1 | Default window size = `$TS` default; the harness resizes to the old picture's size before the shot | yes | P-4, S-* sizes |
| D2 | Labels in Task settings, Hotkey settings, Tools lists come from the `$TS` i18n strings (sentence case, human names) | yes | S-04, S-05, S-02 |
| D3 | Integration page: show the old rows (Chrome/Firefox), or only the macOS rows | old rows; a Rust-only row only with a visible label (rule 4) | F-9 |
| D4 | The mouse-highlighter form lives in the window **and** in Task settings (old behaviour) | yes | F-10 |
| D5 | Rust-only extras: "Legend…" line in the checklist, "Annotate image" in the after-capture list, "Toggle shadow" switch in the editor option bar, bottom status strip in the editor, "Show / Hide" text in the toolbar editor, the word "Recording" in the recording toolbar, "Show in file manager" wording, "Refresh models" / "Open models folder" text buttons in the background remover | remove or label (project rule 4: no unlabelled additions) | S-04, S-07, S-08, S-09, S-10 |
| D6 | Colour emoji in the emoji picker: bundle sprites (licence to check) or accept monochrome | bundle sprites | K-7 |
| D7 | P-2 capture method: (a) CoreGraphics window id as tested, (b) ScreenCaptureKit (untested), (c) a dedicated clean display | (a) in the e2e path only, behind the platform trait | P-2 |
| D8 | Viewer: the old viewer never enlarges a small image (`max-width:100%; object-fit:contain`); Rust enlarged a 320×200 image 7.2× | follow the old rule | S-09 |
| D9 | What raises the error window in Rust (old: `uncaughtException`) | a panic hook that asks the window and waits for *Continue* / *Quit* | F-2 |

---

## K · Shared kit (`crates/ui-kit`): build once, then screens only compose

**Why a kit step at all.** The design tokens are already identical to the design (`crates/ui-kit/src/theme/generated.rs`,
`H_MD` = 34 …). What differs is how windows are *composed*. Evidence from the code:

* `crates/ui-kit/src/widgets/dialog.rs:189` `window_frame` only provides focus, Tab trap and Esc. It draws **no head tile,
  no footer band**. Every windowed prompt (`crates/shell/src/prompts_view.rs`, `features/domain/upload/src/ui/oauth.rs`,
  `features/core/settings/src/ui/{backup,wizard,report}.rs`) therefore draws its own plain text + buttons: this is the
  common cause of ≈ 22 screens that look "flat" next to the old 44 px tile + footer band.
* `crates/ui-kit/src/widgets/overlay_card.rs` already draws the correct head (`.dlg-head`), body (`.dlg-body`) and footer
  (`.dlg-foot`) — but only as a modal on a scrim.
* `crates/ui-kit/src/widgets/surfaces.rs` `card()` has a border and padding but **no title row with icon and action**; the
  tool windows (`features/domain/tools-*/src/ui/widgets.rs`, three separate copies of `render_button`, `render_field`, …)
  draw bare rows instead of the old cards.
* The kit has no banner (red/amber boxed message), no dashed drop zone, no label/value grid, no tool-window frame (grep of
  `crates features` for `banner|drop_zone|kv_grid|tool_frame` finds only unrelated uses).

Exact CSS for every rule below: `spec/design-kit-rules.md` (copied from the design file, with the line numbers).

### K-1 · Window dialog frame (head tile · body · footer band)

| | |
|---|---|
| **Task** | A `dialog_window` widget that fills a window with `.dlg-head` + `.dlg-body` + `.dlg-foot`, reusing the overlay card's drawing. |
| **Evidence** | `s-com-01/02/03`, `s-dest-03/04/06`, `s-new-10`, `s-pipe-04/05/06`, `s-upl-01/02/03`, `s-new-06`, `s-com-04/05/08` (old: tile + footer band; Rust: text at the corner, buttons under the text, left-aligned; see `evidence/s-com-01.dark.jpg`). `s-upl-04` is already right and is the model. |
| **Expected result** | Head: 44 px tile (radius 8) + title 18/24 w600 + optional subtitle 13 px secondary, padding 18 20 6, gap 14 (L455). Body: padding 12 20 16, gap 14, scrolls when too tall (L456). Footer: padding 12 20, 1 px top border, panel background, gap 8, buttons **right-aligned**, optional `.left` group (L457-458). No scrim (the window is the card). |
| **Steps** | 1. In `overlay_card.rs` make `render_head`, `render_body`, `render_foot` reusable (they are private `fn`s; expose crate-internal). 2. New `crates/ui-kit/src/widgets/dialog_window.rs`: `DialogWindowSpec { id, title, subtitle, icon, tone, dismissable }` and `dialog_window(ui, theme, spec, body, foot) -> DialogOutcome` = `window_frame` (focus/Tab/Esc) + the three parts filling `ui.max_rect()`. 3. Export in `widgets/mod.rs`. 4. Footer button order helper: *secondary…, primary* from left to right, all right-aligned (old order: `Cancel`, `No`, `Yes`; `Cancel`, `OK`). 5. At rest no focus halo: the default button takes focus on open but draws the ring only after a key press (old pictures never show it). |
| **Tests** | `crates/ui-kit/tests/dialog_window.rs` (kittest, like `dialog_parity.rs`): (a) head height = 18+44+6 px and tile 44×44; (b) the footer's top edge is 1 px line and the buttons' right edges are 20 px from the window edge; (c) with a body taller than the window the body scrolls and the footer stays visible; (d) Esc answers cancel only when `dismissable`; (e) a freshly opened frame has no focus ring pixels (colour of the accent ring absent around the default button). Each fails on today's `window_frame`. |
| **Verify** | `cargo test -p sx-ui-kit dialog_window` (red first, then green); then S-01. |
| **Done when** | the test file is green; S-01 uses it. |

### K-2 · Buttons: icon, subtle, danger, block

| | |
|---|---|
| **Task** | Prove the existing button variants match the CSS and add only what is missing: a full-width button (the select dialog needs three). Icon (`ButtonSpec.icon`) and key cap (`ButtonSpec.hint`, e.g. `Enter`) already exist and are only *used* by the screens. |
| **Evidence** | `ButtonVariant` already has Default, Primary, Ghost, Subtle, Danger, DangerSolid (`look.rs:23`). The old windows use: Subtle for *Remove Background* / *Analyze image* / *Start encoding* / *Check*-like accent actions (`s-tool-09/13/14`), Danger for *Strip metadata*, *Clear*, *Disconnect*, *Clear all…*; Rust draws plain default buttons (`s-tool-13`: *Analyze image* is subtle-disabled but unlabeled; `s-tool-20`: *Check* grey, old accent with play icon). |
| **Expected result** | `.btn` h 34, padding 0 14, gap 8, radius 6, 13 px w500 (design file L268-290); `.btn.sm` h 28; `.btn.danger`: red text, 45 % red border, 14 % red fill; icons 16 px before the label. |
| **Steps** | 1. Write the geometry test table for each variant from the CSS (red if any value is off). 2. Full-width button: `render_choice` in `crates/shell/src/prompts_view.rs:175` already takes a width; if the kit has no equivalent, add `ButtonSpec.width: Option<f32>` (fills the row, text centred) — only because `s-com-05` and `s-dest-06` need it. 3. Fix only the variants whose test fails (no restyling of passing ones). |
| **Tests** | `crates/ui-kit/tests/kit_parity.rs` new cases `UI-K-2-01..06`: size, padding, radius, danger tints, icon gap, full width, key cap after the label. |
| **Verify** | `cargo test -p sx-ui-kit buttons`. |
| **Done when** | green; screens in S-01..S-12 take variants and icons from the tables. |

### K-3 · Fields and form rows

| | |
|---|---|
| **Task** | Labels left in a column (exists: `form_row`, 150-230 px) **and** labels above the field (missing); number field with unit suffix; textarea with resize grip; mono read-only field. |
| **Evidence** | `s-com-02` (old: label above), `s-dest-03/04` (label above, groups 24 px apart), `s-tool-11` (label above + hint under the field + "QR code size:" spinner with `px`), `s-tool-14/20` (label-left rows, mono fields). Rust `form_row` only supports the label-left layout; unit suffixes are missing in several tools. |
| **Expected result** | `.field` column gap 6, label 13 w500, hint 12/16 tertiary (L377-379); `.input/.select/.num/.textarea` h34, padding 0 10, radius 6, border control (L306); `.num` stepper 22 px wide with divider (L318); `.textarea` min-height 80 padding 8 10 (L319); `.mono` 12 px (L315). |
| **Steps** | 1. `surfaces.rs`: `field(ui, theme, label, hint, body)` (label above). 2. `fields.rs`: `NumberFieldSpec` has no suffix (fields: id, label, min, max, step, enabled, width) → add `suffix: Option<&str>` drawn inside the frame in tertiary 12 px (L316); `TextAreaSpec` has no grip (fields: id, label, hint, rows, read_only, mono, enabled, width) → add a resize grip (the old textareas show one: `s-dest-03`, `s-tool-11`, `s-tool-13`). 3. Use in the screens named in S-01, S-04, S-10. |
| **Tests** | `UI-K-3-01..05`: label above = label bottom ≤ field top − 6; suffix inside frame; grip present; mono font size 12. |
| **Done when** | green. |

### K-4 · Cards, banners, drop zone, key/value grid, status bar

| | |
|---|---|
| **Task** | `card_titled` (icon + title + optional action in the header), `banner` (info/warning/error), `drop_zone`, `kv_grid`, `status_bar` with icon, accent `capsule` with icon. |
| **Evidence** | Old cards with an accent icon in the title: `s-tool-09/10/14/20`, settings pages; banner: red box with a circle-x icon in `s-tool-13`; drop zone: `s-shell-11`, `s-tool-*` image list; kv grid: `s-new-10`, About; status bar with icon: `s-cu-01`, `s-cap-03/05`. Rust draws plain text for each. |
| **Expected result** | `.card` padding 16, gap 12, radius 8, border (L387); `.card-h` 15/600 20 px, icon 18 px accent (L389); `.banner` padding 10 12, gap 10, radius 6, 40 % border, 12 % fill, icon 18 px (L395-396); `.dropzone` padding 24, gap 6, dashed 1.5 px border radius 8, icon 28 px (L504-505); `.kv` columns 180 \| 1fr, gap 6 14 (L399); `.statusbar` h32 padding 0 14 top border (L441). |
| **Steps** | One function per item in `surfaces.rs` (or `surfaces_cards.rs` if the file passes 800 lines — it is 724 now), each with its test. |
| **Tests** | `UI-K-4-01..08`: one per item: sizes and paddings from the CSS. |
| **Done when** | green; the screens that need them in S-* are listed per step. |

### K-5 · Lists, trees, tabs, menus, navigation rows

| | |
|---|---|
| **Task** | List box (inset, 4 px padding, rows 34 px, accent bar on the selected row), tree with child bullets, menu rows 30 px (gradient on hover), tab strip, nav rows. |
| **Evidence** | `s-set-02-actions`, `s-set-01-clipboard-formats`, `s-shell-10/13`, `s-set-03`: old list boxes have an inset background, 34 px rows and an accent-tint row with a 3 px bar; Rust rows are text with no inset. Tools flyout (`s-shell-03`): old row pitch 36 px, Rust 44 px. |
| **Expected result** | `.list` (L403), `.li` min-height 34 padding 6 10 gap 10 (L404), `.li.on` accent-subtle + 3 px bar (L405), `.tree .ti` 34 / child 30, margin-left 22 (L411-413), `.menu .mi` 30 (L418), `.navrail .ni` 31 (L515). |
| **Steps** | `collections.rs`: make `list_box` draw the inset and the bar from the CSS (test first); `tree` child bullet; `context_menu` row height 30; flyout rows 36. |
| **Tests** | `UI-K-5-01..06` geometry from CSS. |
| **Done when** | green. |

### K-6 · Type weights, visible scroll bars, toast card

| | |
|---|---|
| **Task** | Body text weight 400, buttons 500, card title 13/600 (15/600 for page titles), scroll bars that stay visible in long panels, toast card. |
| **Evidence** | `02-differences.md` "two things apply to almost every screen": Rust text heavier; scrolling works with the wheel (verified for Tools flyout, About, Pin options, OCR languages) but the bar is not shown. Toast: old 400×68 card with 36 px tile, Rust 320×96 flat box. |
| **Expected result** | `.title` 18/24 w600; `.heading` 15/20 w600; `.toast` radius 12, border strong, shadow lg, `.body` padding 12 14 gap 10 (L488-489); scroll bars always visible where content overflows. |
| **Steps** | 1. Test first: sample a text node's font weight via the kit font table for the label, nav, list, checkbox, button roles. 2. `crates/ui-kit/src/fonts.rs` / `theme/style.rs`: fix the roles that fail. 3. `egui::ScrollArea::vertical().scroll_bar_visibility(AlwaysVisible)` where the old panel shows a bar: settings nav and content, effects list, OCR languages, pin options, tools flyout. 4. `features/core/notifications/src/ui/render.rs` toast per CSS. |
| **Tests** | `UI-K-6-01..05`. |
| **Done when** | green. |

### K-7 · Emoji (**after D6**)

`features/domain/editor/src/ui/bars_render.rs` emoji grid: bundle sprites (D6) so the picker shows colour glyphs like `s-ed-06`.
Test: the grid cell for U+1F600 is a coloured texture (more than 3 distinct hues), not a monochrome glyph.

---

## F · Behaviour gaps (things that are missing or do nothing, not only look different)

Do these before the screen step that shows their result; each has its own test because a picture can be right while the
function is dead. Source for every "Expected result" is the `$TS` file named in the card (`git show 6f1119d1:<path>`).

### F-1 · Select dialog (`s-com-05`)

| | |
|---|---|
| **Task** | The select dialog exists, looks like the old one and returns the chosen option. |
| **Evidence** | `PromptKind::Select` and a view `render_select_box` (`crates/shell/src/prompts_view.rs:429`, `SelectBoxRequest` in `prompts.rs:293`) exist, but **no code builds a `PromptKind::Select`** (grep, `05` §1), the view draws no head tile and options are small buttons at the left; `upload.dialog.ask` knows no `select-box` kind. The only picture available was `parser-select` (300×238), a different dialog (`s-dest-06`). |
| **Expected result** | `$TS packages/ui-dom/src/dialogs/select-box.tsx`: a windowed dialog 480×360 (`apps/desktop/src/main/dialogs.ts:95`) with head icon `list` and the request title; an optional message in the muted colour; one **full-width** button per option, test id `selectbox-<id>`, the first has autofocus; Esc answers "dismissed" (no id). Picture: `docs/old_screenshot/s-com-05.dark.png` (tile + "Choose a preset" + message + 3 full-width buttons). |
| **Steps** | 1. P-5 hook `prompts.select` (control channel) that pushes `PromptKind::Select` and returns the answer. 2. `prompts_view.rs` `render_select_box`: wrap in `dialog_window` (K-1) with `Icon::List`, title from the request; body = optional muted message + one full-width button per option (K-2); first button takes the focus on open; ids `s-com-05-opt-<n>` stay. 3. `kinds.rs`: size 480×360 for the select kind (P-4). 4. `get_escape_answer` already maps Esc to `PromptAnswer::Select(None)` (`prompts.rs:483`); keep. |
| **Tests** | `UI-F-1-01` (e2e, spec = `$TS` component): ask with 3 options → the window has a head with the title, N full-width buttons of equal width equal to the body width, first focused; `UI-F-1-02` click option 2 → answer `Select(Some(id2))`; `UI-F-1-03` Esc → `Select(None)`; `UI-F-1-04` no message → no message node. |
| **Verify** | `cargo test -p sx-shell prompts`; `cargo xtask e2e --suite layout_parity` then `cargo xtask parity` row `s-com-05`. |
| **Done when** | tests green and `s-com-05` is `ok` in both themes. |

### F-2 · Raise the error window (`s-com-04`)

| | |
|---|---|
| **Task** | An unhandled error shows the error window (title, message, details, *Send bug report*, *Open log file*, *Continue* / *Quit*). |
| **Evidence** | The window and `ErrorWindowRequest` exist (`crates/shell/src/prompts.rs:244`, view `prompts_view.rs:379`); `grep -rn ErrorWindowRequest --include=*.rs crates features apps` finds no constructor outside the shell's own files and tests (`05` §1). So the window can never appear. |
| **Expected result** | `$TS packages/ui-dom/src/dialogs/error-window.tsx:70`; old picture `s-com-04` (760×560 per the design spec `docs/design/screens/12-common-dialogs.md`). **Trigger in `$TS`** (read: `apps/desktop/src/main/index.ts:478-486`): `process.on("uncaughtException", e => errorReporter.report(e))`; the reporter asks the `error` dialog (*Continue* / *Quit*), can open the log file, and quits on *Quit*. Rust has no exceptions: its equivalent would be a panic hook — **owner decision D9** (do not invent it). |
| **Steps** | 1. **D9**: the owner says what raises it in Rust (recommended: a panic hook installed at start-up that pushes `PromptKind::Error` with the panic message + log path and waits for *Continue* / *Quit*, as `createErrorReporter` does; read `packages/core/src/features/**/error-reporter*` for the exact actions before writing). 2. Wire that trigger through `PromptQueue::push(PromptKind::Error(..))`. 3. P-5 hook `prompts.error` for the e2e state. 4. K-1 composition for the look (S-01 step 1). |
| **Tests** | `UI-F-2-01` the D9 trigger opens the error window with the message and the log path; `UI-F-2-02` *Continue* closes it and the app stays alive; `UI-F-2-03` *Quit* quits; `UI-F-2-04` *Open log file* opens the log path (fake shell). |
| **Verify** | `cargo xtask e2e` case + `cargo xtask parity` row `s-com-04`. |
| **Done when** | the window is reachable by the D9 trigger and `s-com-04` is `ok`. **Blocked by:** D9. |

### F-3 · Update window and fake switches (`s-com-08`, `s-cap-03`, digits)

| | |
|---|---|
| **Task** | The e2e build honours `SHAREX_E2E_FAKE_UPDATE`, `SHAREX_E2E_FAKE_CLOCK`, `SHAREX_E2E_FAKE_SCROLL`. |
| **Evidence** | Parsed in `apps/desktop/src/e2e_fakes.rs` (fields `fake_update`, `fake_clock`, `fake_scroll`) and never read (`grep`, `05` §1); `platform.fake.clock.advance` answers "unsupported". |
| **Expected result** | `fake_update` ("the update feed as JSON", `e2e_fakes.rs:27`; the `$TS` counterpart is "the scripted update feed", `apps/desktop/src/main/index.ts:121`, read its JSON shape there) makes the updater return that release, so the update window opens as in `$TS` `packages/ui-dom/src/update/update-message-window.tsx:31`; `fake_clock` (flag `1`/`true`) fixes `now`; `fake_scroll` ("scrolling frames as JSON", `e2e_fakes.rs:33`) feeds scripted scroll frames so `scrolling-capture` reaches *Ready* and `s-cap-04` can be drawn. |
| **Steps** | 1. Where the app builds its platform fakes for e2e (`apps/desktop/src/…` where `e2e_fakes` is used) pass `fake_update` to the fake updater (`crates/platform` already has a fake updater, test `fake_updater_passes_its_contract`). 2. Same for clock and scroll with the existing fake traits. 3. Document in `docs/control-protocol.md`. |
| **Tests** | `UI-F-3-01` with `SHAREX_E2E_FAKE_UPDATE=…` the update window opens with that version string; `UI-F-3-02` with the switch unset it does not; `UI-F-3-03` `fake_scroll` makes the scrolling capture reach *Ready* after Stop. |
| **Done when** | `s-com-08` and `s-cap-04` have pictures. |

### F-4 · Editor *Print* button opens Print options (`s-com-07`)

| | |
|---|---|
| **Evidence** | Click on `bb-print` did nothing (driver); the e2e test at `apps/desktop/tests/e2e/editor_start_and_dialogs.rs:649` is `#[ignore]` with a stale message "not built". |
| **Expected result** | `$TS packages/ui-dom/src/print/print-windows.tsx:69`: the button opens Print options (head tile, "Margin:" number with `px`, 4 checkboxes at 32 px pitch, *Preview…* with eye icon, footer *Cancel* / *Print…*). |
| **Steps** | 1. Wire `bb-print` in `features/domain/editor` to the same request that `print.edit_settings` sends. 2. Window content per S-09 step 9. 3. Remove the `#[ignore]` and fix its message. |
| **Tests** | `UI-F-4-01` click `bb-print` → window kind `print-options` appears; `UI-F-4-02` *Print…* with a fake printer sends the job. |
| **Done when** | the test is not ignored and green; `s-com-07` `ok`. |

### F-5 · Tools flyout rows "Index folder" and "Animated GIF maker" (A5, A6)

| | |
|---|---|
| **Evidence** | Clicking `s-main-tool-job-indexfolder` and the GIF maker row opens nothing (25 s timeout); the tray rows for the same tools open their windows. |
| **Expected result** | The flyout row does what the tray row does (`$TS packages/ui-dom/src/main-window/navigation.tsx:136`). |
| **Steps** | In `features/domain/main-window/src/ui/tools.rs` map the two rows to the same command as the tray ids (`tool:AnimatedGifMaker`, indexer open); `Index folder` first asks for a folder (as old), then opens `directory-indexer`. |
| **Tests** | `UI-F-5-01` click row → window `s-tool-18` (GIF maker) opens; `UI-F-5-02` click `Index folder` + fake folder answer → `s-tool-21` opens. |
| **Done when** | both tests green. |

### F-6 · Import report: "Inert" section, details, collapsible sections (A17, A18; `s-new-04`)

| | |
|---|---|
| **Evidence** | `ReportView.inert` (`features/core/settings/src/flows.rs:64`) has no writer (`grep -rn "\.inert\|inert:" features/core/settings/src`); the report lists `destinations` and `customUploaders` without detail; headings are flat; *Copy report* / *Close* sit in the body (`s-new-04.dark.jpg`). |
| **Expected result** | `$TS packages/ui-dom/src/settings/import-report/import-report.tsx:53-64`, `import-report-text.ts:12`: sections as bordered collapsible boxes "▼ title (n)"; lines carry detail (`destinations: UploadersConfig.json`, `customUploaders: 0 custom uploaders`); section "Inert on this machine (n)" lists keys that import but do nothing here (`B2UploadPath (path): ShareX/%y/%mo`); *Reconnect* per account; footer *Copy report* \| *Close*. |
| **Steps** | 1. The Rust importer has **no inert classification**: `ImportReport` (`features/core/settings/src/install_import.rs:141`) holds only `items`, `secrets_moved`, `secrets_to_reenter`, `integrations_to_reapply`. Port `findInert` (`$TS packages/core/src/services/import-service.ts:38` type and `:211` function; kinds `path`, `device`, `font`; read the whole function first) into `install_import.rs` as `ImportReport.inert`, then map it to `ReportView.inert` (`flows.rs:64`). 2. Add detail strings per line kind (`import-report-text.ts`). 3. Collapsible sections (K-4 card). 4. Footer band (K-1). |
| **Tests** | `UI-F-6-01` importing a folder with an inert key → the report has the "Inert on this machine (1)" section with that key; `UI-F-6-02` a section header toggles its lines; `UI-F-6-03` footer has *Copy report* and *Close*. |
| **NOT VERIFIED** | *Accounts to reconnect* (my fixture produced none; `account_of()` needs a secret named `…OAuth…`). |
| **Done when** | tests green; `s-new-04` `ok`. |

### F-7 · Task settings: missing pages and cards (A10)

(a) Make the nav row **Task** visible on every page (today it is scrolled out of the nav on all pages but the Task page). (b) Add the "Override … settings" card above the fields of **Actions, Advanced, Tools** (and every page that has it in `$TS`). (c) **Tools** page: add the "Screen color picker" card (Format, Format (Ctrl + click), Info text, Show magnifier). (d) Open the **General** page ("Upload result" card + *Destinations…*) and the **Upload** page ("Override upload settings" + hint) for their ids. Sources: `$TS packages/ui-dom/src/settings/workflows/` (task pages; `git grep -n "Override" 6f1119d1 -- packages/ui-dom/src/settings`). Files: `features/domain/workflows/src/task/pages.rs`, `features/domain/workflows/src/ui/task_*.rs`. Tests `UI-F-7-01..04`: for each page, the card titles and control ids of the old page exist (list them from `$TS` in the test, not from Rust). Done when the 21 task-settings ids (`s-set-02` and `s-set-02-actions … s-set-02-watch-folders`) and the 4 overlays `s-set-02a-d` are `ok` (S-04).

### F-8 · Checklist FFmpeg row (A11; `s-set-01-checklist`, `s-new-02`)

Add the **FFmpeg** row (path + version + status pill) as the 6th of 7 rows; remove the Rust-only "Legend…" line (D5). Files: `features/core/permissions/src/ui/checklist.rs`, `onboarding.rs`. Source: `$TS` checklist (`git grep -n "FFmpeg" 6f1119d1 -- packages/ui-dom/src/settings`). Tests `UI-F-8-01`: the checklist has 7 rows in the old order; `UI-F-8-02`: no "Legend" node.

### F-9 · Integration page rows (A12; **decision D3**)

Blocked by D3. After the decision: show the old rows (*Start ShareX when the computer starts*, *Enable Chrome extension support* + *Install ShareX Chrome extension…*, *Enable Firefox addon support* + *Install ShareX Firefox addon…*). The 5 current Rust rows are macOS-adapted and disabled; keep them only with a visible label. Test `UI-F-9-01`: the three old row labels exist; each Install button opens the same URL as `$TS`.

### F-10 · Mouse highlighter form in its window (A7; **decision D4**)

`s-tool-25` (620×820 in the old picture): the full form — mode, three colours + alpha, crosshairs, ripple size/intensity/duration, follow cursor, auto-activate — in the window; today the window shows one sentence. Source `$TS packages/ui-dom/src/tools/mouse-highlighter/mouse-highlighter-windows.tsx:40`. Files `features/domain/tools-screen/src/ui/`. The same form exists in Task settings (`s-set-02-tools-mouse-highlighter`) — reuse one form function for both (not a copy). Tests `UI-F-10-01`: every control of the `$TS` form exists by id; `UI-F-10-02`: changing ripple size changes the setting the highlighter reads.

### F-11 · Editor start screen (A8; `s-ed-02`)

Modal card 720×440 over the editor: left 276 px, five rows with a tile each (Create new image…, Open image file…, Load image from clipboard, Load image from URL…, Exit), right "RECENT FILES" list. Source `$TS packages/ui-dom/src/editor/session/dialogs.tsx:176`. Files `features/domain/editor/src/ui/{start,start_render}.rs`. Tests `UI-F-11-01`: the editor opens the card when started empty; five rows in that order; `UI-F-11-02`: *Exit* closes the editor; `UI-F-11-03`: a recent file appears in the list and a click opens it.

### F-12 · Effects window bottom bar (A9; `s-fx-01`) — **first prove it is missing**

Old: seven buttons (*Open image…, Load from clipboard, Package preset…, Image effects page…, Save image…, Upload image, Close*). Rust picture shows three (*Package…, Help page, Close*) with the Add-effect menu open. **Step 1 is a test, not code:** open the window with no menu and list the buttons by `ui.inspect`; if the four are there, close A9 as a P-3 opener problem; if not, add them (`features/domain/effects/src/ui/render.rs`). Test `UI-F-12-01`: the bottom bar has the seven ids in the old order.

### F-13 · Scrolling capture window states (A15; `s-cap-03`)

Old (`$TS packages/ui-dom/src/capture/scrolling/scrolling-capture-window.tsx:70`): state *Ready*: toolbar *Capture… / Upload / Copy* (icons), *Options…*, a help **icon** button (tooltip text only on hover), centred empty state with icon, status bar. Rust: opens already capturing (matches the old job, `scrolling-capture-service.ts:73`), draws the help text as visible text, no empty-state icon, no status bar, and Stop did not reach *Ready*. Steps: (1) F-3 `fake_scroll`; (2) help = icon button with tooltip; (3) empty state with icon (K-4 `empty_block` exists); (4) `status_bar` (K-4) with the info icon. Tests `UI-F-13-01` no node with the text "Scrolling screenshot help" visible at rest; `UI-F-13-02` status bar exists; `UI-F-13-03` Stop → *Ready* (needs F-3).

### F-14 · Viewer shows small images at their size (D8; `s-view-01`)

Old CSS: `.sx-viewer-image { max-width:100%; max-height:100%; object-fit:contain }` with layer padding 50/90/54 (`packages/ui-dom/src/theme/styles.ts:161`, `shell-styles.ts:120`). Rust scaled a 320×200 image to ≈2300×1440 (`features/domain/viewer/src/ui/model.rs:47`). Fix after D8: fit-down only, never up. Tests `UI-F-14-01`: a 320×200 image in a 2560×1440 window is drawn at 320×200; `UI-F-14-02`: a 4000×3000 image is fitted down inside the padded area.

### F-15 · Pin placement on a multi-display Mac (A19) — report only

`features/domain/pin/src/ui/window.rs:139-152` places the pin from `monitor_size` at origin (0,0); on this 2-display Mac it opened off-screen. **NOT VERIFIED** on a single display, and not a parity item of `$TS`. Do not change until the owner decides; the e2e needs a pin on screen for `s-pin-02` (P-5 last row).

---

## S · Screens (in this order; each uses the kit and F steps it names)

For every screen step: (1) update the opener (P-3) and, for element states, `crop_to` (P-2); (2) write the test first and keep the red output; (3) change the screen to compose kit widgets only; (4) run `cargo xtask e2e --suite layout_parity` then `cargo xtask parity` and read the row of each id in both themes; (5) update `E2E-REPORT.md`. "Expected" in the tables is the **old** picture's description from `02-differences.md` (read the picture itself `docs/old_screenshot/<id>.<theme>.png` for pixel positions); "Steps" are the numbered steps of the card.

### S-01 · Dialogs and prompts (17 screens)

**Uses:** K-1, K-2, K-3, F-1, F-2.  
**Evidence:** Seen: 17 screens, 16 differ. In the 16 that differ the Rust window is text + buttons at the top-left with no head tile and no footer band (`evidence/s-com-01.dark.jpg`, `s-com-02`, `s-dest-03` …); button order is reversed in `s-com-02` (*OK*, *Cancel*), `s-dest-03` (*Send* disabled-looking first), `s-dest-04`; the first control draws a focus ring at rest; `s-dest-04` opens with an **empty Visibility select** (old shows "Unlisted"). `s-upl-04` already has tile, counter and band: it is the model. `s-com-05` and `s-com-04` are in F-1 / F-2.  
**Rust files:** `crates/shell/src/prompts_view.rs` (render fns per kind), `crates/shell/src/prompts.rs`, `features/domain/upload/src/prompts.rs`, `features/domain/tasks/src/ui/upload_windows.rs`, `apps/desktop/src/upload_host.rs:505-529` (where the upload dialogs are built).

**Steps**

1. Wrap every prompt kind in `dialog_window` (K-1): `render_prompt` in `prompts_view.rs:90` calls `window_frame` today; replace by `dialog_window` with a per-kind head (icon, title, subtitle) and a footer; each kind's `render_*` returns only its body (rule 5: one `render_*` per match arm).
2. `s-com-01` message box: head tile by icon (question = accent, warning = amber, error = red; `MessageBoxIcon`), message 17 px / 600 under the head, footer right-aligned in the old order *Yes* (primary), *No*, *Cancel* (the order comes from `$TS packages/ui-dom/src/dialogs/message-box.tsx`; read it, do not copy Rust's order).
3. `s-com-02` input box: grey 13 px label above a full-width field (K-3 `field`), footer *Cancel* then *OK* (**order reversed vs Rust today**); no selected-text highlight and no ring at rest.
4. `s-com-03` output box: the read-only mono area fills the body with a 28 px inset, footer *Copy all* (copy icon) + *Close*.
5. `s-dest-03` email: fields stacked, label 13 px, 6 px to the field, 24 px between groups (K-3); message area 100 px tall with a resize grip; footer *Cancel*, *Send* (send icon, primary). `s-dest-04` YouTube: set the **default Visibility to the first option** ("Unlisted") — a behaviour fix (`get_visibility_index`, `prompts.rs:356`), select 170 px wide; footer *Cancel*, *OK*.
6. `s-dest-06` parser select: same head ("Select") and **full-width** centred buttons (K-2 full width); keep its kind.
7. `s-new-10` server identity: amber shield tile, title, 13 px/1.5 description, `kv_grid` (label column 160 px; Host, Port, Fingerprint, **Previously trusted** only when a pinned key exists — `ServerTrust` data must carry it; check `$TS` `server-trust` request), footer *Cancel upload* | *Trust and continue* (primary).
8. `s-pipe-04` file exists: rebuild from `$TS packages/ui-dom/src/pipeline/file-exists.tsx:102`: amber tile, title "A file with this name already exists", sub line, path chip, "New file name" field, **four action rows** (tile + 15 px title + mono result line): *Use new name* (primary, `Enter` key cap = `ButtonSpec.hint`), *Overwrite*, *Use unique name*, *Cancel* (`Esc` key cap); window 580×540. `s-pipe-05/06`: tile + 17 px title + grey line + checkbox + footer *Cancel* | *Continue* / *Upload* (upload icon).
9. `s-upl-01` clipboard upload: tile, title, "Clipboard content: Text, Length: 00", mono area fills the body, footer *Cancel* + *Upload* (cloud icon). `s-upl-02/03` URL upload / shorten URL: tile, title, subtitle, label **"URL"**, full-width field, footer.
10. `s-new-06` FFmpeg missing (kind `downloader`, 560×310 in Rust, old 520×320): film tile + "FFmpeg is required" 17 px + text; footer *Cancel* | *Choose ffmpeg…* | *Download* (primary). It shares the window with `s-com-09` (progress page); only the prompt page changes here (S-11 for the progress page).
11. Remove the first-control focus ring at rest in all of the above (K-1 step 5).

**Tests (written first, red before the change)**

- UI-S-01-01 (one table-driven test, one row per id from the **old** pictures): for each prompt id the window has `head` (tile 44×44 at x=20,y=18), the title text, a `footer` band whose top border is 1 px, the buttons in the old left-to-right order with their right edges 20 px from the window edge. Expected red for the 16 ids that differ in the pictures and green for `s-upl-04`; the red run is the proof, not this sentence.
- UI-S-01-02 `s-com-02`: focus order and Enter: Enter on the field answers OK with the text; Esc answers cancel.
- UI-S-01-03 `s-dest-04`: the Visibility select shows the first option on open, and *OK* returns it.
- UI-S-01-04 `s-pipe-04`: pressing Enter triggers *Use new name*; pressing Esc triggers *Cancel* (key caps are real shortcuts).
- UI-S-01-05 `s-new-10`: "Previously trusted" row appears only when a pinned key is passed.

**Verify:** `cargo test -p <crate of the screen>` (tests above, red then green); `cargo xtask e2e --suite layout_parity`; `cargo xtask parity` and read the rows of the ids below; `cargo xtask trace --card UI-S-01`.  
**Done when:** the 17 ids are `ok` in both themes (`s-upl-04` stays `close/ok`).

| Screen | Old size | Sev | Expected (old picture) | Steps | `$TS` source |
|---|---|---|---|---|---|
| `s-com-01` | 480×220 | S2 | 44 px icon tile, 17 px message, footer band, buttons right: *Yes* (primary) *No* *Cancel*. | 1,2,11 | `packages/ui-dom/src/dialogs/message-box.tsx:97` |
| `s-com-02` | 520×220 | S2 | grey 13 px label above a full-width field, footer band *Cancel* then *OK*. | 1,3,11 | `packages/ui-dom/src/dialogs/input-box.tsx:35` |
| `s-com-03` | 900×650 | S2 | read-only mono area fills the body (inset 28 px), footer band: *Copy all* (copy icon) + *Close*. | 1,4,11 | `packages/ui-dom/src/dialogs/output-box.tsx:25` |
| `s-com-04` | 760×560 | S4 | **no picture** (nothing raises the error window; the update window needs the fake feed, `01` A2/A4) | F-2, 1 | `packages/ui-dom/src/dialogs/error-window.tsx:70` |
| `s-com-05` | 480×360 | S4 | tile + "Choose a preset" + message + 3 full-width buttons. | F-1 | `packages/ui-dom/src/dialogs/select-box.tsx:26` |
| `s-dest-03` | 620×480 | S2 | frame gap (B1). Old *Cancel*, *Send* (send icon) right; Rust *Send* (no icon, disabled look) then *Cancel* left. Message box has no resize grip | 1,5,11 | `packages/ui-dom/src/upload/option-windows.tsx:28` |
| `s-dest-04` | 600×460 | S2 | frame gap. **Visibility select is empty in Rust** (old shows "Unlisted"); select 240 px wide vs 170; buttons *OK* then *Cancel* left | 1,5,11 | `packages/ui-dom/src/upload/option-windows.tsx:63` |
| `s-dest-06` | 300×238 | S2 | tile + "Select" + 3 full-width centred buttons. | 1,6 | `packages/ui-dom/src/dialogs/parser-select.tsx:28` |
| `s-new-06` | 520×320 | S2 | In Rust this is the same `downloader` window as `s-com-09` (kind `downloader`).  film tile + "FFmpeg is required" 17 px + text; footer band *Cancel* \| *Choose ffmpeg…* \| *Download* (primary). | 1,11 | `packages/ui-dom/src/tools/ffmpeg/ffmpeg-windows.tsx:38` |
| `s-new-10` | 620×440 | S2 | amber shield tile, title, 13 px/1.5 description, key-value rows (label column 160 px grey, values mono; Host, Port, Fingerprint, Previously trusted), footer band *Cancel upload* \| *Trust and continue*. | 1,7,11 | `packages/ui-dom/src/upload/server-trust-prompt.tsx:52` |
| `s-pipe-04` | 580×540 | S3 | amber tile + "A file with this name already exists" + sub line, path chip, "New file name" field, **4 big action rows** (Use new name [Enter chip, primary], Overwrite, Use unique name, Cancel [Esc chip]) each with an icon tile, bold title and mono result name. | 1,8,11 | `packages/ui-dom/src/pipeline/file-exists.tsx:102` |
| `s-pipe-05` | 440×260 | S2 | tile + 17 px title + grey line + checkbox + band *Cancel* \| *Continue* / *Upload* (icon). | 1,8,11 | `packages/ui-dom/src/pipeline/upload-confirm.tsx:42` |
| `s-pipe-06` | 440×260 | S2 | tile + 17 px title + grey line + checkbox + band *Cancel* \| *Continue* / *Upload* (icon). | 1,8,11 | `packages/ui-dom/src/pipeline/upload-confirm.tsx:42` |
| `s-upl-01` | 620×500 | S2 | tile + title + "Clipboard content: Text, Length: 00", mono area fills the body, band *Cancel* + *Upload* (cloud icon). | 1,9,11 | `packages/ui-dom/src/upload/entry-windows.tsx:68` |
| `s-upl-02` | 620×260 | S2 | tile + title + subtitle, label "URL", full-width field, band. | 1,9,11 | `packages/ui-dom/src/upload/entry-windows.tsx:118` |
| `s-upl-03` | 620×260 | S2 | tile + title + subtitle, label "URL", full-width field, band. | 1,9,11 | `packages/ui-dom/src/upload/entry-windows.tsx:118` |
| `s-upl-04` | 680×560 | S0 | **Close (S0).** It already has tile, counter, band. This is the model for the others | model: nothing to change | `packages/ui-dom/src/upload/entry-windows.tsx:161` |

---

### S-02 · Main window, rail, thumbnails, Tools flyout (4 screens)

**Uses:** K-5, K-6, F-5.  
**Evidence:** `s-shell-01/02` are close (S0): rail 1 px lower, heavier text, a 1 px right border on the rail, list text ≈ 2 px larger. `s-shell-01a`: old tile = card with a caption bar **above** the picture, 153 px wide; Rust picture first, name below, 165 px. `s-shell-03` Tools flyout: same rows and groups; **44 px row pitch vs old 36**, **no visible scroll bar** (the panel does scroll: after `ui.wheel dy=-600` the DATA header moved from y=784 to y=184), labels "Animated GIF maker", "Video player", "Animated GIF trimmer" vs old "Animated GIF maker…", "Video player…", "Animated gif trimmer".  
**Rust files:** `features/domain/main-window/src/ui/{render,grid,tools,popup,popups}.rs`.

**Steps**

1. Rail: remove the 1 px right border; label weight 400 and 1 px up; separators 1 px (`.navrail .nsep` L518). Hotkey list text 12 px (the old picture), heading 15 px, subtitle 11 px.
2. Thumbnails (`s-shell-01a`): tile = bordered card, caption bar on top (file name 11 px), picture below, width 153 px, no extra padding.
3. Tools flyout: row pitch 36 px (K-5 `.tool-btn` is 34 + 2 gap), `AlwaysVisible` scroll bar (K-6), column 2 at x = 330 of 640, heading "Tools" 18 px, *Edit tools* ghost button with the pencil icon **left** of the label without overlap.
4. Flyout labels: take them from `$TS packages/ui-dom/src/main-window/navigation.tsx:136` and the tools table (D2): "Animated GIF maker…", "Video player…", "Animated gif trimmer".
5. F-5: wire the rows "Animated GIF maker" and "Index folder".

**Tests (written first, red before the change)**

- UI-S-02-01 flyout: consecutive rows of one group are 36 px apart (from `ui.inspect` bounds).
- UI-S-02-02 flyout scroll: after `ui.wheel` the last group header becomes visible and the scroll-bar node exists at rest.
- UI-S-02-03 flyout label texts equal the `$TS` list (listed in the test).
- UI-S-02-04 thumbnail tile: caption node above the picture node.
- F-5 tests UI-F-5-01/02.

**Verify:** `cargo test -p <crate of the screen>` (tests above, red then green); `cargo xtask e2e --suite layout_parity`; `cargo xtask parity` and read the rows of the ids below; `cargo xtask trace --card UI-S-02`.  
**Done when:** `s-shell-01 01a 02 03` are `ok`; both flyout rows open their windows.

| Screen | Old size | Sev | Expected (old picture) | Steps | `$TS` source |
|---|---|---|---|---|---|
| `s-shell-01` | 900×720 | S0 | **Close.** Rail, header and hotkey list match. Rust: rail text 1 px lower and heavier, 1 px right border on the rail, list text ≈2 px larger | 1 | `packages/ui-dom/src/main-window/main-window.tsx:210` |
| `s-shell-01a` | 900×720 | S1 | **Old tile:** card with a caption bar **on top** (file name 11 px), then the picture, 153 px wide. | 2 | (no id in source; find by visible text) |
| `s-shell-02` | 236×682 | S0 | **Close.** Same 15 rows, icons, chevrons, 3 separators. Rust heavier text, separators thicker | 1 | `packages/ui-dom/src/main-window/navigation.tsx:299` |
| `s-shell-03` | 640×576 | S2 | heading "Tools" + *Edit tools* (pencil, ghost), captions SCREEN / IMAGES / VIDEO / DATA / SYSTEM, 2 columns, row pitch 36 px, scrollbar. | 3,4,5 | `packages/ui-dom/src/main-window/navigation.tsx:136` |

---

### S-03 · Small shell windows (10 screens)

**Uses:** K-1, K-2, K-4, K-6.  
**Evidence:** 10 screens; `s-shell-05` (Start screen) and `s-shell-06` (About) are S3 rebuilds (`evidence/s-shell-05.dark.jpg`). About overflows: the Team and Links content is cut off without a scroll bar. The toast is a flat 320×96 box with text at the corner; the old toast is a 400×68 card with a 36 px tile.  
**Rust files:** `crates/shell/src/app_windows/{start_screen,about}.rs`, `features/core/logs/src/ui/debug_log.rs`, `features/core/notifications/src/ui/render.rs`, `features/domain/actions-toolbar/src/ui/{strip_render,editor_render,quick_render}.rs`.

**Steps**

1. Start screen (`s-shell-05`, `$TS packages/ui-dom/src/app-windows/start-screen.tsx:103`): two columns. Left 320 px: accent glow top-left, 64 px gradient tile with the share icon, caption "SHAREX" 11 px letter-spaced accent, "Welcome to ShareX" 22 px/600, subtitle, three feature cards 260×40 with icon tile, footer "Open source • Built for <OS>" (`start-screen.tsx:55-56`: the OS name comes from the platform, so "macOS" on a Mac). Right: "Make ShareX yours", Language select, two bordered switch rows (`.switch-row` L337), *Dark | Light* segmented with icons, "Follow system accent color" switch row, six swatches + colour dropdown, hint, *Get started →* bottom right.
2. About (`s-shell-06`): two columns. Left 240 px: glow, 48 px tile, "ShareX" 20 px/700, key/value list, update card with check icon, copyright pinned bottom. Right: Team + Links inside a **scroll area** with a visible bar (K-6).
3. Debug log (`s-shell-07`): four ghost buttons with icons; the inset log fills the window; footer pinned with the link in accent.
4. Toast (`s-shell-08`, `s-com-10`): K-6 card 400×68 (tile 36, bold title "ShareX", one grey line); the opener must produce the old text "Unable to find a window with specified window title" (P-3). Owner rule (memory): fixed size; overflowing text goes to a red notice in the main UI.
5. Actions toolbar (`s-shell-09`): bordered pill, camera icon + "ShareX" + the configured icons, sized to its content (205×54 for 2 items; P-4). Toolbar editor (`s-shell-10`): *+ Add… ▾*, *Remove* (trash), ↑ ↓, bordered list, rows with the job icon, a separator row = labelled divider; remove the extra "Show / Hide" text (D5).
6. Drop window (`s-shell-11`): dashed 16 px border, upload icon, centred "Drop here" (K-4 `drop_zone`).
7. Quick task menu (`s-shell-12`): a menu (K-5): *Continue* (play icon, accent), divider, 28 px text rows, divider, *Cancel* (× icon); height to content (349).
8. Quick task editor (`s-shell-13`): toolbar with icons, bordered list, two-line rows (13 px / 11 px grey, 16 px gap), grey hint, footer band *Close*. The `$TS` default is 760×640 (`index.ts:1216`), the same as Rust; the old picture is harness-sized (P-4 group B).

**Tests (written first, red before the change)**

- UI-S-03-01 Start screen: both columns exist; left column 320 px wide; the right column has two switch rows, a Dark|Light segmented control and *Get started*; clicking *Get started* closes the window and saves the chosen language/theme (behaviour from `$TS`).
- UI-S-03-02 About: scrolling the right column reveals "Links"; the scroll-bar node exists.
- UI-S-03-03 toast: card is 400×68; with a 300-char message it is still 400×68 and the main window shows the red notice (owner rule).
- UI-S-03-04 quick task menu: the window height equals the sum of its rows (content-sized); *Continue* is the first row.
- UI-S-03-05 drop window: dropping a file on it starts the upload job (behaviour).

**Verify:** `cargo test -p <crate of the screen>` (tests above, red then green); `cargo xtask e2e --suite layout_parity`; `cargo xtask parity` and read the rows of the ids below; `cargo xtask trace --card UI-S-03`.  
**Done when:** the 10 ids are `ok`.

| Screen | Old size | Sev | Expected (old picture) | Steps | `$TS` source |
|---|---|---|---|---|---|
| `s-com-10` | 400×68 | S3 | **Old 400×68:** rounded card with border and shadow, 36 px info tile, bold "ShareX", one grey line. **Rust 320×96:** flat box, title and text stacked at the corner, no tile. Text also differs (Rust shows "Capture failed: no window was selected", old "Unable to find a window with specified window title") | 4 | `packages/ui-dom/src/notification/toast.tsx:99` |
| `s-shell-05` | 1000×720 | S3 | two columns. Left 320 px: accent glow, 64 px gradient logo tile, "SHAREX 00" caption, "Welcome to ShareX", 3 feature cards, footer. Right: "Make ShareX yours": Language select, 2 switch rows in bordered cards, *Dark\|Light* segmented, accent switch row, 6 swatches + colour select, hint, *Get started →* bottom-right. | 1 | `packages/ui-dom/src/app-windows/start-screen.tsx:103` |
| `s-shell-06` | 920×540 | S3 | two columns; left 240 px: glow, 48 px gradient logo tile, "ShareX", key/value list (Version, Commit, Electron, Chromium, Node.js, Platform), update card with check icon, copyright pinned to the bottom; the right panel is empty in this picture. | 2 | `packages/ui-dom/src/app-windows/about.tsx:116` |
| `s-shell-07` | 850×600 | S2 | bordered buttons with icons (*Loaded components, Copy all, Open log file…, Upload log…*), bordered inset log filling the window, footer "Startup path:" + accent link pinned at the bottom. | 3 | `packages/ui-dom/src/app-windows/debug-log.tsx:38` |
| `s-shell-08` | 400×68 | S3 | **Old 400×68:** rounded card with border and shadow, 36 px info tile, bold "ShareX", one grey line. **Rust 320×96:** flat box, title and text stacked at the corner, no tile. Text also differs (Rust shows "Capture failed: no window was selected", old "Unable to find a window with specified window title") | 4 | `packages/ui-dom/src/notification/toast.tsx:102` |
| `s-shell-09` | 205×54 | S2 | rounded bordered pill: camera icon, "ShareX", the 2 configured icons. | 5 | `packages/ui-dom/src/actions-toolbar/actions-toolbar-window.tsx:38` |
| `s-shell-10` | 620×570 | S2 | *+ Add… ▾*, *Remove* (trash), up/down; bordered list card; rows with the job icon; separator row = labelled divider "SEPARATOR". | 5 | `packages/ui-dom/src/actions-toolbar/actions-toolbar-editor.tsx:39` |
| `s-shell-11` | 150×150 | S2 | dashed 16 px-radius border, upload icon, "Drop here" centred. | 6 | `packages/ui-dom/src/upload/drop-window.tsx:37` |
| `s-shell-12` | 320×349 | S3 | menu card: *Continue* (play icon, accent), divider, 28 px text rows, divider, *Cancel* (× icon). | 7 | `packages/ui-dom/src/pipeline/quick-task-menu.tsx:51` |
| `s-shell-13` | 1000×700 | S2 | toolbar with icons (+ Add…, Edit…, Remove, ↑, ↓, *Reset…* right), bordered list, rows with 13 px title + 11 px grey description, grey hint, footer band *Close*. | 8 | `packages/ui-dom/src/actions-toolbar/quick-task-editor.tsx:66` |

---

### S-04 · Settings and Task settings pages (40 screens)

**Uses:** K-2, K-3, K-4, K-5, K-6, F-7, F-8, F-9.  
**Evidence:** Settings window 950×720: sidebar width, card width and page structure already match (measured; do not change them). Differences are inside the pages (`02-differences.md` §4): heavier text, missing search icon, labels differ, missing cards/lists, buttons without icons. `s-set-02*` (Task settings, 21 ids + 4 overlays): the **Task** nav row is scrolled out of view, the "Override … settings" card is missing on Actions / Advanced / Tools, the Tools page lacks the "Screen color picker" card, and the openers land on different pages (P-3).  
**Rust files:** `features/core/settings/src/ui/{pages,render,render_editors,editors,page_icons,window,windows}.rs`, `features/domain/workflows/src/ui/task_*.rs`, `features/domain/workflows/src/task/pages.rs`, `features/core/permissions/src/ui/checklist.rs`.

**Steps**

1. Frame: search field with the magnifier icon (K-3 `text_field_icon` exists); nav rows weight 400, children 11-12 px; page title 15/600; card title 13/600; checkbox 14 px; visible scroll bars on the nav and the content (K-6).
2. `s-set-01` General: the tray-action selects show **names** ("Open main window", "Capture region", "Clipboard upload with content viewer" with ellipsis, K-3), *Edit quick task menu…* with its icon.
3. `s-set-01-theme`: swatch + hex **dropdown** (not a text field); the theme select appears only when "Follow system theme" is off (behaviour).
4. `s-set-01-paths`: mono path field + *Browse…* + *Open…* on one row, "Preview: …" line, screenshots card with *Open…*; fix the right-edge overflow.
5. `s-set-01-integration`: D3 → F-9.
6. `s-set-01-main-window`: width × height fields and *Reset* on one row.
7. `s-set-01-clipboard-formats`, `s-set-02-actions`: add the inset list box (K-5) with buttons *+ Add…*, *Edit…*, *Remove* (icons).
8. `s-set-01-checklist`, `s-new-02`: F-8 (FFmpeg row, one list with dividers, status pills with icon, no "Legend…" line, fix the description overflow).
9. `s-set-01-print`, `-settings`, `-history`, `-upload`, `-proxy`, `-advanced`: button icons; hint grey 11 px; labels from `$TS` (D2).
10. Task settings (`s-set-02*`): F-7 (Task nav row, override cards, Screen color picker card, General and Upload pages); the Task page select shows the human name; after-capture labels sentence case from `$TS` i18n; remove "Annotate image" (D5); the list is enabled when the override is on.
11. `s-set-02-tools-mouse-highlighter`: colour row = swatch + hex dropdown + alpha spinner on one row; ripple spinners 90 px; labels in a left column (K-3). Reuse the form of F-10.
12. Overlays `s-set-01a`, `s-set-02a-d`: card with a footer band (K-1 frame, overlay card variant) cropped to the card (P-2); remove the extra "Show / Hide" text (D5).

**Tests (written first, red before the change)**

- UI-S-04-01 (table-driven over the 40 ids): the page's card titles and control ids from `$TS` exist, in the old order. The expected lists are written in the test from the old pictures / `$TS` source, one row per page.
- UI-S-04-02 nav "Task" row (`s-set-nav-task`) is visible without scrolling on every task page.
- UI-S-04-03 theme page: toggling "Follow system theme" shows / hides the theme select.
- UI-S-04-04 clipboard-formats: the list box exists and *Remove* is disabled until a row is selected.
- F-7, F-8, F-9 tests.

**Verify:** `cargo test -p <crate of the screen>` (tests above, red then green); `cargo xtask e2e --suite layout_parity`; `cargo xtask parity` and read the rows of the ids below; `cargo xtask trace --card UI-S-04`.  
**Done when:** all 40 ids `ok`; the settings tests green.

| Screen | Old size | Sev | Expected (old picture) | Steps | `$TS` source |
|---|---|---|---|---|---|
| `s-new-02` | 662×538 | S2 | Row **FFmpeg missing**; rows are separate cards (old: one list with dividers); status is coloured text (old: pill with icon); extra "Legend…" line; the Accessibility description runs into the status text *(same family as `s-set-01-checklist`)*  | 8 | `packages/ui-dom/src/onboarding/checklist-page.tsx:24` |
| `s-set-01` | 950×720 | S2 | Tray-action selects show **job ids in Title Case** in Rust ("Rectangle Region", "Clipboard Upload With Content Viewer") where the old shows names ("Capture region", "Clipboard upload with content vie…" with ellipsis + caret). *Edit quick task menu…* has an icon in old | 1,2 | `packages/ui-dom/src/settings/application/application-settings.tsx:43` |
| `s-set-01-advanced` | 950×720 | S1 | Same cards (Application, Hotkeys, Clipboard). Visible scrollbar in old; "Hotkey repeat interval" shows 500 vs masked `000` | 1,9 | `packages/ui-dom/src/settings/application/*` |
| `s-set-01-checklist` | 950×720 | S2 | Row **FFmpeg missing**; rows are separate cards (old: one list with dividers); status is coloured text (old: pill with icon); extra "Legend…" line; the Accessibility description runs into the status text | 1,8 | `packages/ui-dom/src/settings/application/*` |
| `s-set-01-clipboard-formats` | 950×720 | S2 | Old: hint + inset list box + *Add… / Edit… / Remove* with icons; Rust: hint + three text buttons, no list box | 1,7 | `packages/ui-dom/src/settings/application/*` |
| `s-set-01-history` | 950×720 | S0 | **Close.** Same rows and labels | 1,9 | `packages/ui-dom/src/settings/application/*` |
| `s-set-01-integration` | 950×720 | S2 | **Different option set** (see `01-missing` A12) | 1,5 | `packages/ui-dom/src/settings/application/*` |
| `s-set-01-main-window` | 950×720 | S1 | Old: "Thumbnail size:" two fields `000 × 000` + *Reset* on **one row**; Rust: fields and *Reset* on three rows | 1,6 | `packages/ui-dom/src/settings/application/*` |
| `s-set-01-paths` | 950×720 | S2 | Old: personal folder is a mono field "Default" + *Browse…* + *Open…* on one row + "Preview: …"; Rust: path printed as text, lone *Browse…*, **no Open…**, no preview. Screenshots folder card: old fields 280 px, "Preview: …/Screenshots/0000-00", *Open…*; Rust fields 230 px, resolved path as plain text, no *Open…*, **card overflows to the right edge** … | 1,4 | `packages/ui-dom/src/settings/application/*` |
| `s-set-01-print` | 950×720 | S1 | *Image print settings…* has the sliders icon in old only | 1,9 | `packages/ui-dom/src/settings/application/*` |
| `s-set-01-proxy` | 950×720 | S0 | **Layout ok (tool).** | 1,9 (close already) | `packages/ui-dom/src/settings/application/*` |
| `s-set-01-settings` | 950×720 | S1 | Old: *Export…* / *Import…* (icons), *Import from an existing ShareX…*, *Reset settings…* (reset icon), hint grey 11 px. Rust: no icons, hint white 12 px | 1,9 | `packages/ui-dom/src/settings/application/*` |
| `s-set-01-theme` | 950×720 | S2 | Old "Application theme" card has only *Follow system theme* (checked); Rust shows it unchecked **and** a Theme select (state differs). Accent colour: old swatch + hex in a **dropdown**; Rust swatch + text field | 1,3 | `packages/ui-dom/src/settings/application/*` |
| `s-set-01-upload` | 950×720 | S0 | Same fields. Rust shows real data (32 KiB, 1), old masked | 1,9 | `packages/ui-dom/src/settings/application/*` |
| `s-set-01a` | 520×414 | S1 | Rust windows show the overlays correctly inside the settings window (Add action, Add watch folder, Notification buttons, Customize toolbar). Old pictures are the **dialog card only** (520×414, 520×590, 520×374, 520×366, 760×538), so the tool cannot compare them yet (P-2). By eye: the Rust cards are ≈ 35 % smaller type, no footer band. `s-set-02d` rows … | 12 | `packages/ui-dom/src/settings/application/clipboard-formats-editor.tsx:70` |
| `s-set-02` | 950×720 | S2 | "Task:" select shows the **name** "Capture region" and the checklist of 16 after-capture tasks is **enabled**, sentence case ("Show quick task menu", "Save image to file as…", "Print image"). | 1,10 | `packages/ui-dom/src/settings/task/task-settings.tsx:70` |
| `s-set-02-actions` | 950×720 | S2 | "Override … settings" cards and the *Screen color picker* card are missing; the Actions page has no list box (see A10, A14) | 7,10 | `packages/ui-dom/src/settings/task/*` |
| `s-set-02-advanced` | 950×720 | S2 | "Override … settings" cards and the *Screen color picker* card are missing; the Actions page has no list box (see A10, A14) *(same family as `s-set-02-actions`)*  | 10 | `packages/ui-dom/src/settings/task/*` |
| `s-set-02-capture` | 950×720 | S1 | Same content and frame gaps; `s-set-02-upload` and `-upload-file-naming` both open the *File naming* child where the old shows the *Upload* page ("Override upload settings" + "Upload" card with the hint "Naming, clipboard upload and filters are on the pages below.") *(same family as `s-set-02-tools-image-editor`)*  | 10 | `packages/ui-dom/src/settings/task/*` |
| `s-set-02-capture-ocr` | 950×720 | S1 | Same content and frame gaps; `s-set-02-upload` and `-upload-file-naming` both open the *File naming* child where the old shows the *Upload* page ("Override upload settings" + "Upload" card with the hint "Naming, clipboard upload and filters are on the pages below.") *(same family as `s-set-02-tools-image-editor`)*  | 10 | `packages/ui-dom/src/settings/task/*` |
| `s-set-02-capture-region` | 950×720 | S1 | Same content and frame gaps; `s-set-02-upload` and `-upload-file-naming` both open the *File naming* child where the old shows the *Upload* page ("Override upload settings" + "Upload" card with the hint "Naming, clipboard upload and filters are on the pages below.") *(same family as `s-set-02-tools-image-editor`)*  | 10 | `packages/ui-dom/src/settings/task/*` |
| `s-set-02-capture-screen-recorder` | 950×720 | S1 | Same content and frame gaps; `s-set-02-upload` and `-upload-file-naming` both open the *File naming* child where the old shows the *Upload* page ("Override upload settings" + "Upload" card with the hint "Naming, clipboard upload and filters are on the pages below.") *(same family as `s-set-02-tools-image-editor`)*  | 10 | `packages/ui-dom/src/settings/task/*` |
| `s-set-02-defaults` | 950×720 | S1 | "Task:" select shows the **name** "Capture region" and the checklist of 16 after-capture tasks is **enabled**, sentence case ("Show quick task menu", "Save image to file as…", "Print image"). *(same family as `s-set-02`)*  | 10 | `packages/ui-dom/src/settings/task/*` |
| `s-set-02-general` | 950×720 | S2 | Rust opens *Notifications* for both; the old *General* page ("Upload result" card, *Destinations…*) is not shown (see A10). Notifications page: same Sounds + Toast cards; Rust labels column differs (right-aligned vs left) | 10 | `packages/ui-dom/src/settings/task/*` |
| `s-set-02-general-notifications` | 950×720 | S2 | Rust opens *Notifications* for both; the old *General* page ("Upload result" card, *Destinations…*) is not shown (see A10). Notifications page: same Sounds + Toast cards; Rust labels column differs (right-aligned vs left) *(same family as `s-set-02-general`)*  | 10 | `packages/ui-dom/src/settings/task/*` |
| `s-set-02-image` | 950×720 | S1 | Same content and frame gaps; `s-set-02-upload` and `-upload-file-naming` both open the *File naming* child where the old shows the *Upload* page ("Override upload settings" + "Upload" card with the hint "Naming, clipboard upload and filters are on the pages below.") *(same family as `s-set-02-tools-image-editor`)*  | 10 | `packages/ui-dom/src/settings/task/*` |
| `s-set-02-image-effects` | 950×720 | S1 | Same content and frame gaps; `s-set-02-upload` and `-upload-file-naming` both open the *File naming* child where the old shows the *Upload* page ("Override upload settings" + "Upload" card with the hint "Naming, clipboard upload and filters are on the pages below.") *(same family as `s-set-02-tools-image-editor`)*  | 10 | `packages/ui-dom/src/settings/task/*` |
| `s-set-02-image-thumbnail` | 950×720 | S1 | Same content and frame gaps; `s-set-02-upload` and `-upload-file-naming` both open the *File naming* child where the old shows the *Upload* page ("Override upload settings" + "Upload" card with the hint "Naming, clipboard upload and filters are on the pages below.") *(same family as `s-set-02-tools-image-editor`)*  | 10 | `packages/ui-dom/src/settings/task/*` |
| `s-set-02-tools` | 950×720 | S2 | "Override … settings" cards and the *Screen color picker* card are missing; the Actions page has no list box (see A10, A14) *(same family as `s-set-02-actions`)*  | 10 | `packages/ui-dom/src/settings/task/*` |
| `s-set-02-tools-image-editor` | 950×720 | S1 | Same content and frame gaps; `s-set-02-upload` and `-upload-file-naming` both open the *File naming* child where the old shows the *Upload* page ("Override upload settings" + "Upload" card with the hint "Naming, clipboard upload and filters are on the pages below.") | 10 | `packages/ui-dom/src/settings/task/*` |
| `s-set-02-tools-mouse-highlighter` | 950×720 | S2 | fields disabled (feature off); colour = swatch + hex **dropdown** + a small alpha spinner on the **same row**; ripple spinners 90 px; labels in a left column. | 11 | `packages/ui-dom/src/settings/task/*` |
| `s-set-02-upload` | 950×720 | S2 | "Task:" select shows the **name** "Capture region" and the checklist of 16 after-capture tasks is **enabled**, sentence case ("Show quick task menu", "Save image to file as…", "Print image"). *(same family as `s-set-02`)*  | 10 | `packages/ui-dom/src/settings/task/*` |
| `s-set-02-upload-clipboard` | 950×720 | S1 | "Task:" select shows the **name** "Capture region" and the checklist of 16 after-capture tasks is **enabled**, sentence case ("Show quick task menu", "Save image to file as…", "Print image"). *(same family as `s-set-02`)*  | 10 | `packages/ui-dom/src/settings/task/*` |
| `s-set-02-upload-file-naming` | 950×720 | S2 | "Task:" select shows the **name** "Capture region" and the checklist of 16 after-capture tasks is **enabled**, sentence case ("Show quick task menu", "Save image to file as…", "Print image"). *(same family as `s-set-02`)*  | 10 | `packages/ui-dom/src/settings/task/*` |
| `s-set-02-upload-filters` | 950×720 | S1 | "Task:" select shows the **name** "Capture region" and the checklist of 16 after-capture tasks is **enabled**, sentence case ("Show quick task menu", "Save image to file as…", "Print image"). *(same family as `s-set-02`)*  | 10 | `packages/ui-dom/src/settings/task/*` |
| `s-set-02-watch-folders` | 950×720 | S1 | "Task:" select shows the **name** "Capture region" and the checklist of 16 after-capture tasks is **enabled**, sentence case ("Show quick task menu", "Save image to file as…", "Print image"). *(same family as `s-set-02`)*  | 10 | `packages/ui-dom/src/settings/task/*` |
| `s-set-02a` | 520×590 | S1 | Rust windows show the overlays correctly inside the settings window (Add action, Add watch folder, Notification buttons, Customize toolbar). Old pictures are the **dialog card only** (520×414, 520×590, 520×374, 520×366, 760×538), so the tool cannot compare them yet (P-2). By eye: the Rust cards are ≈ 35 % smaller type, no footer band. `s-set-02d` rows … *(same family as `s-set-01a`)*  | 12 | `packages/ui-dom/src/settings/task/editors.tsx:293` |
| `s-set-02b` | 520×374 | S1 | Rust windows show the overlays correctly inside the settings window (Add action, Add watch folder, Notification buttons, Customize toolbar). Old pictures are the **dialog card only** (520×414, 520×590, 520×374, 520×366, 760×538), so the tool cannot compare them yet (P-2). By eye: the Rust cards are ≈ 35 % smaller type, no footer band. `s-set-02d` rows … *(same family as `s-set-01a`)*  | 12 | `packages/ui-dom/src/settings/task/editors.tsx:365` |
| `s-set-02c` | 520×366 | S1 | Rust windows show the overlays correctly inside the settings window (Add action, Add watch folder, Notification buttons, Customize toolbar). Old pictures are the **dialog card only** (520×414, 520×590, 520×374, 520×366, 760×538), so the tool cannot compare them yet (P-2). By eye: the Rust cards are ≈ 35 % smaller type, no footer band. `s-set-02d` rows … *(same family as `s-set-01a`)*  | 12 | `packages/ui-dom/src/settings/task/editors.tsx:170` |
| `s-set-02d` | 760×538 | S1 | Rust windows show the overlays correctly inside the settings window (Add action, Add watch folder, Notification buttons, Customize toolbar). Old pictures are the **dialog card only** (520×414, 520×590, 520×374, 520×366, 760×538), so the tool cannot compare them yet (P-2). By eye: the Rust cards are ≈ 35 % smaller type, no footer band. `s-set-02d` rows … *(same family as `s-set-01a`)*  | 12 | `packages/ui-dom/src/settings/task/*` |

---

### S-05 · Hotkey settings (1 screen)

**Uses:** K-2, K-3, K-5, D2.  
**Evidence:** `s-set-03` 680×600: Rust lists raw job ids ("RectangleRegion", "PrintScreen", "ScreenRecorderGIF"), a number chip, the word "Registered", no column header, no pencil (`evidence/s-set-03.dark.jpg`).  
**Rust files:** `features/domain/workflows/src/ui/hotkey_{window,render,rows,state}.rs`, `job_picker.rs`.

**Steps**

1. Toolbar: *+ Add*, *Remove* (trash), *Edit task…* (pencil), *Duplicate* (copy), ↑, ↓ (arrow icons, not words), *Reset…* ghost at the right (`$TS packages/ui-dom/src/settings/workflows/hotkey-settings.tsx:223`).
2. Column header TASK / HOTKEY (11 px caps, `.table th`, K-5).
3. Rows full width: 215 px task select (job icon + **human name** from the `$TS` job table), pencil button, 190 px hotkey field centred (`^⌥1`), green check icon instead of the word "Registered"; selected row = accent bar + tint (K-5 `.li.on`).

**Tests (written first, red before the change)**

- UI-S-05-01 no row label equals a raw job id (compare with the `$TS` names list written in the test).
- UI-S-05-02 *Remove* removes the selected row; ↑/↓ reorder; the header texts are "TASK" and "HOTKEY".

**Verify:** `cargo test -p <crate of the screen>` (tests above, red then green); `cargo xtask e2e --suite layout_parity`; `cargo xtask parity` and read the rows of the ids below; `cargo xtask trace --card UI-S-05`.  
**Done when:** `s-set-03` is `ok`.

| Screen | Old size | Sev | Expected (old picture) | Steps | `$TS` source |
|---|---|---|---|---|---|
| `s-set-03` | 680×600 | S3 | **S3 rebuild.**  toolbar with icons (+ Add, Remove, Edit task…, Duplicate, ↑ ↓) and *Reset…* ghost on the right; header TASK … HOTKEY; each row: 215 px task select (icon + **name**), pencil button, 190 px hotkey field `^⌥1`, green check; selected row = accent bar + tint. | 1,2,3 | `packages/ui-dom/src/settings/workflows/hotkey-settings.tsx:223` |

---

### S-06 · Destinations, custom uploader, remote storage, OAuth, response window (6 screens)

**Uses:** K-1..K-5.  
**Evidence:** `s-dest-01` close in structure but styling differs; `s-cu-01`, `s-cu-01a`; new pictures this round: `s-dest-02` OAuth (Rust 500×**120**, old 500×196: no tile, title, band), `s-dest-05` response (top tabs vs old left nav; URL as bare text), `s-dest-07` remote storage (Rust shows **no account**: the state differs; layout: toolbar without icons, "Location /" row).  
**Rust files:** `features/domain/upload/src/ui/{render,render_account,render_lists,render_service,custom_*,oauth}.rs`, `features/domain/remote-storage/src/ui/`, `features/domain/tasks/src/ui/` (response window).

**Steps**

1. `s-dest-01`: tree with magnifier search, group icon rows, child bullets, selected = accent pill; right pane header (icon + name 16 px/600); cards *Status / Account / Albums / Settings*; left-aligned grey labels; icons on *Open authorization page*, *Refresh token*; **Disconnect = Danger** (K-2); *Refresh albums* full width.
2. `s-cu-01`: library row (accent bar, "{ }" tile, name + domain), count **pill**, *New* (+) and *Import…* icons, search icon, *Clear all…* Danger; grey labels left; Parameters/Headers rows 27 px with *+ Add*; footer status bar with the check icon.
3. `s-cu-01a`: 560 px card with the sections "Response text", "URL syntax", "Result"; footer *Close*.
4. `s-dest-02` OAuth listener: dialog window (K-1): shield tile + "Authorization", the text, indeterminate bar (K-4 `.progress.indeterminate`), footer band with *Cancel* at the right; 500×196.
5. `s-dest-05` response window: server-icon tile + "Upload response" + subtitle, **left nav** (Result / Response info / Response text, icons, selected = accent pill) instead of top tabs, *Copy URL* / *Open URL* with icons, "URL" label and the URL in a bordered mono field (`$TS packages/ui-dom/src/upload/response-window.tsx:106`).
6. `s-dest-07` remote storage: toolbar (Provider select 130 px with label above, *Create folder…*, *Upload…* with icons), path field, ↑ / refresh icon buttons + search with magnifier in one row, sort chips *Name ▲ / Size / Modified* above a table with folder/file icons, status bar "N file(s), N folder(s) · size total"; opener uses the mock account (P-3).

**Tests (written first, red before the change)**

- UI-S-06-01 `s-dest-01`: *Disconnect* is the Danger variant (error-coloured text); the tree selected row has the accent bar.
- UI-S-06-02 `s-dest-02`: *Cancel* stops the listener and closes (behaviour), the bar is indeterminate.
- UI-S-06-03 `s-dest-05`: nav items Result / Response info / Response text switch the content; *Copy URL* puts the URL in the clipboard (fake clipboard).
- UI-S-06-04 `s-dest-07`: with a mock account the table lists a folder and a file with icons; the status bar text has the counts.
- UI-S-06-05 `s-cu-01`: *Clear all…* is Danger; selecting a library row shows the accent bar.

**Verify:** `cargo test -p <crate of the screen>` (tests above, red then green); `cargo xtask e2e --suite layout_parity`; `cargo xtask parity` and read the rows of the ids below; `cargo xtask trace --card UI-S-06`.  
**Done when:** the 6 ids `ok`.

| Screen | Old size | Sev | Expected (old picture) | Steps | `$TS` source |
|---|---|---|---|---|---|
| `s-cu-01` | 1000×700 | S2 | Same structure.  library item = selected row (accent bar, "{ }" tile, name 12 px + domain 10 px), count pill "1 uploader", *New* (+), *Import…* (icon), search with magnifier, *Clear all…* **red outline**; Method/Request URL labels left grey 12 px; Parameters/Headers rows 27 px with *+ Add*. | 2 | `packages/ui-dom/src/settings/custom-uploaders/custom-uploader-settings.tsx:362` |
| `s-cu-01a` | 560×476 | S2 | three labelled sections "Response text", "URL syntax", "Result" in a 560 px card. | 3 | `packages/ui-dom/src/settings/custom-uploaders/custom-uploader-settings.tsx:480` |
| `s-dest-01` | 1000×700 | S2 | Same two panes. **Old tree:** search with magnifier, group rows with icon, children with "·" bullets, selected "Imgur" = filled accent pill. | 1 | `packages/ui-dom/src/settings/destinations/destination-settings.tsx:49` |
| `s-dest-02` | 500×196 | S2 | dialog card with shield tile + "Authorization" title, text, indeterminate bar, footer band with *Cancel* right. | 4 | `packages/ui-dom/src/settings/destinations/editors.tsx:57` |
| `s-dest-05` | 820×600 | S2 | server-icon tile + "Upload response" + subtitle; **left nav** (Result / Response info / Response text, icons, selected = accent tint pill); *Copy URL* / *Open URL* (icons); "URL" label and the URL in a bordered mono field. | 5 | `packages/ui-dom/src/upload/response-window.tsx:106` |
| `s-dest-07` | 1000×650 | S3 | State differs: Rust has **no account** ("No remote storage account is configured.", red "Unknown storage provider:"), old shows a mock SFTP account with a folder and a file. Layout:  *Provider* label above a 130 px select; *Create folder…* / *Upload…* (icons) top right; path field; ↑ / refresh icon buttons + search with magnifier in one row; header chips … | 6 | `packages/ui-dom/src/tools/remote-storage/remote-storage-browser.tsx:196` |

---

### S-07 · Capture overlays, auto capture, recording, colour picker (9 screens)

**Uses:** K-2, K-4, F-3, F-13.  
**Evidence:** 9 screens. `s-cap-01` is close (S1: toolbar icons are outlines where the old are filled shapes). `s-cap-02` colour picker card **exists** and has the same width (x 60-197); differences are the fixture size (old fake display 300×200, Rust 400×300: P-3) and a small crosshair box in Rust. `s-cap-03` see F-13. `s-cap-04` has no Rust picture (F-3). `s-cap-05` auto capture, `s-rec-01/02/03` recorder bar, options bar, FFmpeg options, `s-com-06` colour picker window: structure differs (`02` §3).  
**Rust files:** `features/domain/capture/src/ui/{toolbar,overlay}.rs`, `features/domain/auto-capture/src/ui/render.rs`, `features/domain/scrolling/src/ui/render.rs`, `features/domain/recording/src/ui/render.rs`, `features/domain/tools-screen/src/ui/{screen_render,color_render}.rs`.

**Steps**

1. `s-cap-01`: toolbar icons are **filled** shapes like the old (row 1: select, filled square, filled circle, arrow, pen, line, drop, filled square; row 2: three icons), width 384 (`$TS packages/ui-dom/src/capture/region-overlay/region-overlay.tsx:565`).
2. `s-cap-02`: fixture size 300×200 for this state (P-3); remove the crosshair box if `$TS` draws none (`screen-color-picker-window.tsx:118`; read first).
3. `s-cap-03`: F-13.
4. `s-cap-04`: after F-3 take the picture; compare with the old; fix what differs (not yet known).
5. `s-cap-05` auto capture (`auto-capture-window.tsx:62`): two cards *Capture area* / *Timing* (K-4), radios *Custom region / Fullscreen* (not a tab control), spinner with suffix "seconds" (K-3), checkboxes "Automatically minimize to tray", "Wait until tasks complete", *Start* with the play icon at the right, status bar "Ready"; wording from `$TS`; window 460×498 (P-4).
6. `s-rec-01` recorder bar (`recorder-bar.tsx:154`): pill 420×52, no word "Recording" (D5), red-outlined stop. `s-rec-02` setup bar (`recorder-setup.tsx:66`): pill, cursor icon disabled when the feature is off. `s-rec-03` FFmpeg options (`ffmpeg-options-window.tsx:68`): header tile, two cards, label column 180 px + 450 px selects, footer band *Reset options* (icon).
7. `s-com-06` colour picker window (`color-picker-window.tsx:162`): labelled grid (Color mode, Color name, Hex, Decimal, Alpha, Red, Green, Blue, Hue °, Saturation %, Brightness %, Cyan %, Magenta %, Yellow %, Key %), *Current* swatch + *Copy* dropdown, icons on *Pick color from screen…* / *…clipboard*, segmented *Recent colors | Standard colors*; 790×600.

**Tests (written first, red before the change)**

- UI-S-07-01 `s-cap-05`: the Start button is at the right of the footer and has the play icon; the radios are two, in the old order.
- UI-S-07-02 `s-rec-01`: no node with the text "Recording"; the stop button has the error-coloured outline.
- UI-S-07-03 `s-com-06`: the 15 labelled fields exist in the old order; editing Hex updates Red/Green/Blue.
- UI-S-07-04 `s-cap-01`: the toolbar icon ids and their order equal the old list (row 1 eight, row 2 three).
- F-13 tests.

**Verify:** `cargo test -p <crate of the screen>` (tests above, red then green); `cargo xtask e2e --suite layout_parity`; `cargo xtask parity` and read the rows of the ids below; `cargo xtask trace --card UI-S-07`.  
**Done when:** the 9 ids `ok`.

| Screen | Old size | Sev | Expected (old picture) | Steps | `$TS` source |
|---|---|---|---|---|---|
| `s-cap-01` | 400×300 | S1 | **Close (tool: "layout close").** Dim, frame, coordinate label, magnifier all match. Toolbar differs: old 8 icons on row 1 (select, **filled** square, **filled** circle, arrow, pen, line, drop, filled square) and 3 on row 2; Rust 9 **outline** icons + grid icon on row 1 and 4 on row 2; toolbar 384 vs 370 px wide | 1 | `packages/ui-dom/src/capture/region-overlay/region-overlay.tsx:565` |
| `s-cap-02` | 300×200 | S1 | **Corrects my earlier doubt: the card exists.** Same structure: frozen screen, a card with a magnified loupe, a colour bar and the hex ("#F79B32" old, "#D67332" Rust). Sizes differ because the old harness used a 300×200 fake display and the Rust fixture is 400×300 (P-3). The card is the same width in both (x 60-197, measured on the pictures); the loupe … | 2 | `packages/ui-dom/src/tools/color-picker/screen-color-picker-window.tsx:118` |
| `s-cap-03` | 900×618 | S3 | toolbar *Capture…* (primary, scan icon) \| *Upload* \| *Copy* (icons, disabled) at the left, *Options…* (sliders icon) and a **?** icon button at the right; centred empty state (scan icon + "Select a scrollable window to begin"); **status bar** at the bottom (info icon + "Ready"). | F-13 | `packages/ui-dom/src/capture/scrolling/scrolling-capture-window.tsx:70` |
| `s-cap-04` | 300×168 | S4 | **no picture** (needs a real scroll, `01` A4) | F-3, 4 | (no id in source; find by visible text) |
| `s-cap-05` | 460×498 | S3 | two cards. "Capture area" (crop icon; radios *Custom region / Fullscreen*, "No region selected" mono, *Select region…* with icon), "Timing" (stopwatch icon; "Repeat time:" spinner with "seconds" suffix, 2 checkboxes), primary *Start* (play icon) right-aligned, status bar "Ready" with stopwatch icon. | 5 | `packages/ui-dom/src/capture/auto-capture/auto-capture-window.tsx:62` |
| `s-com-06` | 790×600 | S2 | Same widgets, different arrangement.  labelled grid (Color mode, Color name, Hex/Decimal/Alpha/Red, Green/Blue/Hue °/Saturation %, Brightness %/Cyan %/Magenta %/Yellow %, Key %), *Current* swatch + *Copy* dropdown, *Pick color from screen…* / *Pick color from clipboard* with icons, segmented *Recent colors \| Standard colors*. | 7 | `packages/ui-dom/src/tools/color-picker/color-picker-window.tsx:162` |
| `s-rec-01` | 420×52 | S1 | rounded pill, red dot + mono `00:00:00`, stop (red outline), mic-off, pause, restart, close. | 6 | `packages/ui-dom/src/recording/recorder-bar.tsx:154` |
| `s-rec-02` | 860×470 | S1 | pill toolbar (record circle active, speaker ▾, mic ▾, camera ▾, stopwatch ▾, cursor **disabled**, sparkle ▾, gear, ×) in an 860×470 window. | 6 | `packages/ui-dom/src/recording/recorder-setup.tsx:66` |
| `s-rec-03` | 940×688 | S2 | header tile (video icon) + "Screen recording" + subtitle; underline tabs; two bordered cards *FFmpeg executable* (terminal icon, checkbox, path + *Browse…*) and *Capture sources* (label column 180 px, select 450 px, info line); footer band *Reset options* (icon). | 6 | `packages/ui-dom/src/settings/ffmpeg/ffmpeg-options-window.tsx:68` |

---

### S-08 · Pipeline windows (after capture, before upload, after upload) (3 screens)

**Uses:** K-1, K-4.  
**Evidence:** 3 screens (S2): Rust adds an "Annotate image" row that the old app does not have (D5), uses a different "Show file in explorer" wording, the preview picture is not centred in its card, the *Upload* button draws a focus ring at rest, long labels in the formats list overflow.  
**Rust files:** `features/domain/tasks/src/ui/{render,chrome,after_upload,upload_windows}.rs`.

**Steps**

1. Remove the "Annotate image" row (D5) and use the `$TS` wording (`packages/ui-dom/src/pipeline/after-capture.tsx:80`, `before-upload.tsx:75`, `upload/after-upload-window.tsx:77`).
2. Centre the preview in its card (checker visible above and below).
3. No ring on *Upload* at rest (K-1 step 5).
4. Wrap long labels in the formats list at ≈ 100 px (K-4 `kv_grid`); 6 px scroll bar in the task list.

**Tests (written first, red before the change)**

- UI-S-08-01 the after-capture list has no "Annotate image" row and its labels equal the `$TS` list.
- UI-S-08-02 the preview node is centred in its card (centre difference ≤ 1 px).

**Verify:** `cargo test -p <crate of the screen>` (tests above, red then green); `cargo xtask e2e --suite layout_parity`; `cargo xtask parity` and read the rows of the ids below; `cargo xtask trace --card UI-S-08`.  
**Done when:** the 3 ids `ok`.

| Screen | Old size | Sev | Expected (old picture) | Steps | `$TS` source |
|---|---|---|---|---|---|
| `s-pipe-01` | 1040×680 | S1 | **Close.** Same tile, 3 tabs, checkbox list, file name + copy button, *Cancel* + *Continue* (Enter chip). Rust adds an "Annotate image" row; says "Show in file manager" (old "Show file in explorer"); the old list has a 6 px scrollbar; preview image scaled to the top (old centred) | 1,2 | `packages/ui-dom/src/pipeline/after-capture.tsx:80` |
| `s-pipe-02` | 900×560 | S1 | **Close.** *Upload* has a halo at rest in Rust; preview placement as above | 1,3 | `packages/ui-dom/src/pipeline/before-upload.tsx:75` |
| `s-pipe-03` | 940×580 | S1 | **Close.** The value column overlaps the label column for long labels ("Linked Thumbnail for Forums" runs into its value) because the label does not wrap (old wraps at ≈100 px) | 1,4 | `packages/ui-dom/src/upload/after-upload-window.tsx:77` |

---

### S-09 · Editor, effects, viewer, pin, print (17 screens)

**Uses:** K-1, K-2, K-3, K-4, F-4, F-11, F-12, F-14.  
**Evidence:** 17 screens. `s-ed-01` editor is **close**: same 28 tools in the same order; differences are in the option bar (old: fill toggle, colour swatches with carets, thickness / line-style / corner dropdowns, dashed-box toggle; Rust: one red swatch, three plain selects and a "Toggle shadow" **switch with text**), the zoom control (old has a magnifier icon), and an extra bottom status strip ("100%", "400 × 300") that the old editor does not have. Dialogs inside the editor are ≈ 35 % smaller than the old cards (insert image 380×190 vs 620×312). `s-fx-03`: the in-window confirmation says "ShareX - Confirmation", the old title is "Continue?". `s-pin-02` is off-screen on this Mac (F-15).  
**Rust files:** `features/domain/editor/src/ui/{start,start_render,render,bars_render,panels_render}.rs`, `crates/ui-kit/src/widgets/toolbar_dialog.rs`, `features/domain/effects/src/ui/render.rs`, `features/domain/viewer/src/ui/render.rs`, `features/domain/pin/src/ui/render.rs`, `features/domain/print/src/ui/options_render.rs`.

**Steps**

1. Editor dialogs scale: draw the operation dialogs with K-1 at the design size (body 14 px, title 18 px) — fixes `s-ed-03 04 05 06 07a 08` and `s-fx-02` (old sizes from the pictures).
2. `s-ed-01` option bar: icon-based controls per `$TS` (find the option bar in `packages/ui-dom/src/editor/`); remove the "Toggle shadow" text switch and the bottom status strip unless the owner keeps them labelled (D5); add the magnifier icon to the zoom control.
3. `s-ed-02` Start screen: F-11.
4. `s-ed-03` resize/new image: labels *Width:* / *Height:*, "pixels" suffix, *Background:* radios + swatch dropdown (K-3). `s-ed-04` exit confirmation: wording from `$TS` ("Exit Confirmation", "There are unsaved changes. Would you like to save the changes before closing the image editor?"), buttons *Cancel / No / Yes*. `s-ed-05`: per picture.
5. `s-ed-07` effects panel: 282 px, search with magnifier, captions RECENT / FAVORITES / ADJUSTMENTS (caps), effect rows as button rows with icon (K-5). `s-ed-08`: remove "Show / Hide" text (D5), scroll bar.
6. `s-ed-06` emoji: K-7 (D6).
7. `s-fx-01`: F-12 (bottom bar) and the opener leaves no menu open. `s-fx-02`: wording "Open effects folder", "Create package". `s-fx-03`: title **"Continue?"**, same message, buttons *No | Yes*, card 460×174 (cropped; P-2).
8. `s-pin-01`: three full-width action rows with icon tiles. `s-pin-03`: 4-card grid + preview column + scroll bar. `s-pin-02`: after P-2 / F-15.
9. `s-com-07` Print options: F-4; height 420; cards per `$TS print-windows.tsx:69`: head tile + "Print options" + subtitle, "Margin:" number with `px` inside and stepper, four checkboxes at a 32 px pitch, *Preview…* (eye icon), footer *Cancel* | *Print…* (printer icon, primary). `s-view-01`: F-14.

**Tests (written first, red before the change)**

- UI-S-09-01 `s-fx-03`: title text equals "Continue?" (old picture) and the dialog is 460×174.
- UI-S-09-02 `s-ed-04`: the three buttons in the old order; Esc = Cancel.
- UI-S-09-03 `s-ed-03`: *Width:* and *Height:* fields have the "pixels" suffix; entering 0 is rejected as in `$TS`.
- UI-S-09-04 `s-ed-07`: three captions in the old order; typing in the search filters the effect rows.
- UI-S-09-05 `s-com-07`: four checkboxes at a 32 px pitch.
- F-4, F-11, F-12, F-14 tests.

**Verify:** `cargo test -p <crate of the screen>` (tests above, red then green); `cargo xtask e2e --suite layout_parity`; `cargo xtask parity` and read the rows of the ids below; `cargo xtask trace --card UI-S-09`.  
**Done when:** the 17 ids `ok`.

| Screen | Old size | Sev | Expected (old picture) | Steps | `$TS` source |
|---|---|---|---|---|---|
| `s-com-07` | 470×420 | S2 | printer head tile + "Print options" + subtitle; "Margin:" label left, number field with "px" inside and stepper at x≈270-440; 4 checkboxes at a 32 px pitch; *Preview…* (eye icon); footer band *Cancel* \| *Print…* (printer icon, primary). | 9 | `packages/ui-dom/src/print/print-windows.tsx:69` |
| `s-ed-01` | 1238×640 | S1 | **Close.** Main toolbar (same 28 tools, same order) and bottom pill match. **Differences:** the tool option bar: old = icon-based (fill toggle, **colour swatches with carets**, "• 4" thickness dropdown, line-style dropdown, corner-radius dropdown, dashed-box toggle at the right); Rust = one red swatch, three plain selects ("4", "Solid", "4") and a … | 2 | `packages/ui-dom/src/editor/editor-view.tsx:165` |
| `s-ed-02` | 720×440 | S3 | see A8 | 3 | `packages/ui-dom/src/editor/session/dialogs.tsx:176` |
| `s-ed-03` | 420×312 | S2 | tile + "New Image" 18 px; "Width:" / "Height:" labels, 130 px fields with "pixels" + stepper; "Background:" radios *Transparent / Solid color* + swatch dropdown; band *Cancel \| OK*. | 1,4 | `packages/ui-dom/src/editor/session/dialogs.tsx:35` |
| `s-ed-04` | 480×194 | S2 | amber tile, "Exit Confirmation", "There are unsaved changes. Would you like to save the changes before closing the image editor?", band *Cancel \| No \| Yes*. | 1,4 | `packages/ui-dom/src/editor/session/dialogs.tsx:205` |
| `s-ed-05` | 620×312 | S1 | Structure right (tile, title, subtitle, 3 option cards / search + filter + grid) but ≈ **35 % smaller** (Rust card 380×190 vs old 620×312). Emoji grid shows empty boxes (no colour emoji font) | 1,4 | `packages/ui-dom/src/editor/pickers/insert-image.tsx:51` |
| `s-ed-06` | 560×576 | S1 | Structure right (tile, title, subtitle, 3 option cards / search + filter + grid) but ≈ **35 % smaller** (Rust card 380×190 vs old 620×312). Emoji grid shows empty boxes (no colour emoji font) | 1,6 | `packages/ui-dom/src/editor/pickers/emoji-picker.tsx:45` |
| `s-ed-07` | 282×640 | S2 | 282 px panel, accent icon + "Image effects", search with magnifier "(230)", captions RECENT / FAVORITES / ADJUSTMENTS, each effect a **button row** with icon (34 px). | 5 | (no id in source; find by visible text) |
| `s-ed-07a` | 380×186 | S1 | Same structure at ≈65 % scale. The Rust opener showed *Brightness*, not *Alpha* (state differs) | 1 | (no id in source; find by visible text) |
| `s-ed-08` | 760×538 | S1 | Same content; Rust rows carry the text "Show / Hide" next to each toggle (extra), hotkey boxes 36 px, no scrollbar | 1,5 | `packages/ui-dom/src/editor/toolbar/toolbar-customization.tsx:85` |
| `s-fx-01` | 1180×760 | S2 | Rust picture has the *Add effect* menu open (state differs). Bottom bar: see A9 | 7 | `packages/ui-dom/src/image-effects/image-effects-window.tsx:315` |
| `s-fx-02` | 680×354 | S2 | tile + "Package preset", *Assets folder* + path + *Browse…*, *Package file* + path + *Browse…*, switch "Overwrite an existing package", band *Open effects folder* (icon) \| *Create package* \| *Close*. | 1,7 | `packages/ui-dom/src/image-effects/packager-dialog.tsx:55` |
| `s-fx-03` | 460×174 | S1 | 44 px question tile, title **"Continue?"** 18 px, message "Clear all effects from the selected preset?", footer band *No* \| *Yes* (primary). **Rust (inside the 1180×760 window, not cropped):** smaller card, title **"ShareX - Confirmation"** (different text), same message, *No* \| *Yes*. The text of the title is wrong against the old app | 7 | `packages/ui-dom/src/image-effects/packager-dialog.tsx:17` |
| `s-pin-01` | 560×360 | S2 | tile (pin icon) + title + subtitle and **3 full-width action rows** (icon tile + 15 px title: *Select region…, From clipboard, Select image…*). | 8 | `packages/ui-dom/src/pin/pin-startup.tsx:30` |
| `s-pin-02` | 224×124 | S4 | not captured | 8 | `packages/ui-dom/src/pin/pinned-window.tsx:154` |
| `s-pin-03` | 760×560 | S2 | 4-card grid (Size and opacity, Placement, Appearance, Minimized preview), labels above 100 px fields, preview panel on the right with *Cancel / Save*. | 8 | `packages/ui-dom/src/pin/pin-options.tsx:28` |
| `s-view-01` | 2560×1440 | S2 | State differs: the old folder has 2 images.  the 320×200 image at 100 % in the centre of a near-black backdrop, a small **<** previous button at the left edge, a caption pill "2 / 2 · viewer.png · 320 × 200" at the bottom. | 9 | `packages/ui-dom/src/image-viewer/image-viewer-window.tsx:155` |

---

### S-10 · Tool windows (28 screens)

**Uses:** K-2, K-3, K-4, K-5, F-5, F-10.  
**Evidence:** Compared by eye this round for `s-tool-09 10 11 13 14 20 21 24`; the rest in the previous round (`02` §8). The pattern is the same in all: **the old tool windows are built from cards** (icon title, label-left rows, icon buttons, accent action button at the bottom or right, banners for errors) and **the Rust windows are one column of bare rows** (`evidence/s-tool-14.dark.jpg`, `s-tool-20`). Rust also adds text buttons that the old window does not have (`s-tool-09`: *Refresh models*, *Open models folder*, a solid blue *Open guide page…*: D5). Three crates each carry their own `widgets.rs` with the same `render_*` helpers (`features/domain/tools-image/src/ui/widgets.rs`, `tools-video`, `tools-screen`, `tools-data`).  
**Rust files:** `features/domain/tools-image/src/ui/*`, `tools-video/src/ui/*`, `tools-screen/src/ui/*`, `tools-data/src/{ocr,qr,hash,metadata,indexer}/ui`.

**Steps**

1. **Build one tool-window frame first** (kit, K-4 follow-up): `tool_frame(ui, theme, ToolSpec { toolbar, left: Option<Pane>, centre: Pane, right_cards: [Card], action: Option<Action>, status: Option<..> })` in `crates/ui-kit` (one file `tool_frame.rs`), composed of the K-4 `card_titled`, `banner`, `drop_zone`, K-5 `list_box`, K-2 buttons. The per-crate `widgets.rs` helpers call the kit widgets (keep their names; only their drawing changes — no refactor of callers).
2. Port the windows in this order, **one commit each**: image `s-tool-01 03 06 04 05 02 08 07`; data/AI `s-tool-12 20 10 11 09 13`; video/GIF `s-tool-15 16 17 18 19 14`; screen/system `s-tool-21 22 23 24 26 27 25 28`.
3. Per-tool content comes from the old picture and `02-differences.md` §8 (cards, labels, controls). Examples already read: `s-tool-09` top bar (path field, *Browse…*, Models select + refresh and folder icon buttons, *Open guide page…* ghost with external-link icon, Device select), bordered preview panel, bottom bar *Remove Background* (subtle, wand icon) left and *Save* / *Save as…* right; `s-tool-10` two panes, left cards *Recognition* and *Services*; `s-tool-11` white 210 px QR square + *Copy image / Save… / Upload*; `s-tool-13` Result pane with banner "Configure an API key in Options before analyzing."; `s-tool-14` cards *Input file*, *Encoding*, *Quality*, *Output*; `s-tool-20` cards *Files*, *Results* with label-left rows and the progress bar **inside** the first card; `s-tool-21` segmented HTML|Text|XML|JSON and the output pane.
4. Specific items: `s-tool-05` 3×3 position grid (accent square), opacity slider with value, rotation; `s-tool-12` *Strip metadata* = Danger; `s-tool-26` *Clear* = Danger, two panes; `s-tool-22` **checkboxes** (not switches, B8) and a footer with *Toggle borderless*; `s-tool-27` icon chips 3+2 grid, "Brightness" label, ×; `s-tool-15/19` player stage, transport row, timeline strip, Start/End with jump buttons, "Trim mode" radios, *Save trimmed …* (scissors) + folder button; `s-tool-16` 2-column cards + contact-sheet card with a **switch**; `s-tool-17` black stage + pill control bar, volume slider inside the window; `s-tool-25` F-10; `s-tool-21` F-5 + layout; `s-tool-24` ruler: frame itself NOT VERIFIED (S0).

**Tests (written first, red before the change)**

- UI-S-10-01 (table-driven over the 28 tools): the `$TS` card titles, field labels and button labels exist as nodes in the old order (the lists are written in the test from the old pictures).
- UI-S-10-02 danger buttons (`s-tool-12`, `s-tool-26`) use the Danger variant; accent action buttons use the Subtle/Primary variant named by the old picture.
- UI-S-10-03 `s-tool-20`: the progress bar node is inside the *Files* card bounds.
- UI-S-10-04 behaviour per tool already tested in the feature crates must stay green (no test edited).

**Verify:** `cargo test -p <crate of the screen>` (tests above, red then green); `cargo xtask e2e --suite layout_parity`; `cargo xtask parity` and read the rows of the ids below; `cargo xtask trace --card UI-S-10`.  
**Done when:** the 28 ids `ok` (`s-tool-24` and `s-tool-28` already are).

| Screen | Old size | Sev | Expected (old picture) | Steps | `$TS` source |
|---|---|---|---|---|---|
| `s-tool-01` | 980×650 | S3 | Layout card: *Orientation* seg, *Alignment* seg, *Spacing*/*Wrap after* spinners with "px", *Auto fill background*, full-width *Combine images* | 1,2 | `packages/ui-dom/src/tools/image-tools/image-batch-windows.tsx:296` |
| `s-tool-02` | 680×520 | S3 | "Image" / "Output folder" rows (label above, 490 px field + *Browse…*), card *Split layout* (Columns/Rows spinners, 4-cell preview, "Grid size: 0 × 0"), *Split image* bottom-right. Rust: unlabeled fields, "2 × 2", small *Split*. (Captured at the forced old size) | 1,2 | `packages/ui-dom/src/tools/image-tools/image-single-windows.tsx:53` |
| `s-tool-03` | 1180×650 | S3 | cards *Resize image* (Width/Height px, *Resize mode* seg Fill\|Fit\|Stretch) and *Output* | 1,2 | `packages/ui-dom/src/tools/image-tools/image-batch-windows.tsx:44` |
| `s-tool-04` | 1180×740 | S3 | cards *Output* (format, bit depth, compression + hint, filter, background colour swatch) and *Output* (template, folder); *Convert images* | 1,2 | `packages/ui-dom/src/tools/image-tools/image-batch-windows.tsx:119` |
| `s-tool-05` | 1220×930 | S3 | *Type* seg Text\|Image, text, font size, colour dropdown, **3×3 position grid**, margin, opacity slider + value, rotation. Rust: 9 radios "top-left…bottom-right" | 1,2,4 | `packages/ui-dom/src/tools/image-tools/image-batch-windows.tsx:202` |
| `s-tool-06` | 900×590 | S3 | cards *Thumbnail size* (Width/Height px, JPEG quality slider), *Output*; *Generate thumbnails* | 1,2 | `packages/ui-dom/src/tools/image-tools/image-batch-windows.tsx:90` |
| `s-tool-07` | 1180×760 | S3 | top bar *Image 0 [field] Choose…* ×2 + seg *Slider\|Diff View*; empty state with split icon. Rust: 2 stacked buttons + 2 text lines | 1,2 | `packages/ui-dom/src/tools/image-tools/image-single-windows.tsx:119` |
| `s-tool-08` | 860×570 | S3 | "Image" field + *Browse…*, dashed drop zone, cards *Sizes* (6 checkboxes "N pixels") and *Bit depth*, *Convert…*. Rust: a row of 6 checkboxes "16 px … 256 px", radios "32"/"8", small button | 1,2 | `packages/ui-dom/src/tools/image-tools/image-single-windows.tsx:219` |
| `s-tool-09` | 1080×720 | S2 | top bar: path field + *Browse…*, "Models" label + select + refresh and folder **icon buttons**, *Open guide page…* (external-link icon, ghost), "Device" select; a large bordered preview panel with centred grey "Select an image to preview it here."; bottom bar: *Remove Background* (wand icon, accent-subtle) left, *Save* / *Save as…* (icons, disabled) right. | 1,2,3 (D5) | `packages/ui-dom/src/tools/background-remover/background-remover-window.tsx:65` |
| `s-tool-10` | 940×680 | S2 | two panes. Left 250 px: *Select region…* / *Select image…* (icons); card *Recognition* (icon): "Language:" + select + full-width *Manage languages…* and *OCR help…* (help icon), "Scale factor:" spinner, *Single line* and *Copy recognized text automatically* as **bordered switch rows**; card *Services* (globe icon): select + gear, *Close after opening* … | 1,2,3 | `packages/ui-dom/src/tools/ocr/ocr-window.tsx:92` |
| `s-tool-11` | 940×610 | S2 | toolbar with icons (*Scan screen*, *Scan region…*, *Scan image…*); two panes: left "Content" label + textarea with grip + grey hint + "QR code size:" spinner `000 px`; right pane with a **white 210 px square** ("Enter content to generate a QR code") and *Copy image* / *Save…* / *Upload* (icons, disabled) under it. | 1,2,3 | `packages/ui-dom/src/tools/qr-code/qr-code-window.tsx:99` |
| `s-tool-12` | 900×650 | S3 | tile + "No file selected" + subtitle, *Open…* / *Copy all* / *Strip metadata* (red) with icons, "Metadata" + "0 tags" pill + search, big empty state. Rust: plain text, no icons, *Strip metadata* not red | 1,2,4 | `packages/ui-dom/src/tools/metadata/metadata-window.tsx:115` |
| `s-tool-13` | 1000×650 | S2 | two panes. Left 290 px: file-name chip + *Select region…* / *Select image…* (icons), checkered preview with the picture, "Prompt" label, select, textarea with grip, **full-width accent-subtle *Analyze image* (sparkle icon)**. Right: "Result" + *Options…* (gear) / *Reload options* (refresh) / *Copy all* (icons), tall result area, **red error banner** … | 1,2,3 | `packages/ui-dom/src/tools/analyze-image/analyze-image-windows.tsx:83` |
| `s-tool-14` | 850×600 | S2 | three cards: *Input file* (film icon; label-left "Input file:" + field + *Browse…*), side by side *Encoding* (chip icon; "Video encoder:" label above a 320 px select) and *Quality* (sliders icon; "Use a target bitrate" checkbox, "Constant quality:", slider with "Higher quality / Smaller file" and value), *Output* (download icon; "Folder:" label-left + … | 1,2,3 | `packages/ui-dom/src/tools/video-converter/video-converter-window.tsx:102` |
| `s-tool-15` | 900×720 | S3 | "VIDEO" caption + *Open video…* (folder icon), 670×205 player stage, transport row, **timeline strip**, Start/End fields with jump buttons, Duration, reset icon, "Trim mode" radios, *Save trimmed video…* (scissors) + folder button. Rust: a row of text buttons, no stage/timeline | 1,2,4 | `packages/ui-dom/src/tools/video-trimmer/video-trimmer-window.tsx:133` |
| `s-tool-16` | 900×820 | S3 | 2-column cards *Thumbnails* / *Output*, full-width card *Combined contact sheet* with a **switch** "Create contact sheet", 2-column grids, *Create thumbnails* (icon). Rust: one column, labels left, checkbox, small button | 1,2,4 | `packages/ui-dom/src/tools/video-thumbnailer/video-thumbnailer-window.tsx:75` |
| `s-tool-17` | 960×600 | S3 | black stage with film icon "Open or drop a video to begin", **pill control bar** at the bottom (folder, prev, play, next, time, seek, volume, fullscreen). Rust: grey page, plain row of text buttons "Previous frame / Play / Next frame / Mute", the volume slider runs **past the right edge** | 1,2,4 | `packages/ui-dom/src/tools/video-player/video-player-window.tsx:117` |
| `s-tool-18` | 1120×650 | S3 | 3 panes (list, "Preview" + "0 frames · 0 ms" chip, cards *Animation* / *Output*), *Create GIF…*. Rust: bare controls, no panes | 1,2 | `packages/ui-dom/src/tools/gif-maker/gif-maker-window.tsx:102` |
| `s-tool-19` | 900×720 | S3 | like the video trimmer, "Frame 0 of 0" slider, *Save trimmed GIF…* + *Show output folder…* | 1,2,4 | `packages/ui-dom/src/tools/gif-trimmer/gif-trimmer-window.tsx:156` |
| `s-tool-20` | 700×560 | S2 | card *Files* (copy icon): "Compare two files" checkbox, "File:" label-left + field + *Browse…*, "Hash type:" label-left + select, progress bar; card *Results* (# icon): "Result" and "Target hash" label-left + mono fields; accent *Check* (play icon) bottom right. | 1,2,3,4 | `packages/ui-dom/src/tools/hash-checker/hash-checker-window.tsx:52` |
| `s-tool-21` | 980×680 | S3 | top row (path field, *Browse…*, *Generate output* with play icon, disabled); two panes: left 240 px cards *Index options* (list icon; **segmented** HTML\|Text\|XML\|JSON; "Maximum depth:" spinner + hint "0 is unlimited"; 5 checkboxes) and *HTML output* (3 checkboxes, "CSS file" field + *Browse…*), a visible scroll bar; right pane "Generated output" with … | 1,2,3,4, F-5 | `packages/ui-dom/src/tools/directory-indexer/directory-indexer-window.tsx:45` |
| `s-tool-22` | 580×520 | S2 | tile + title, cards *Window* (select + field, 2 columns) and *Options* (3 **checkboxes**), band with *Toggle borderless* (icon). Rust: **switches** instead of checkboxes, labels above, no band | 1,2,4 | `packages/ui-dom/src/tools/window-tools/window-tools-windows.tsx:46` |
| `s-tool-23` | 940×650 | S3 | toolbar [*Pick window* \| *Pick control* \| select], cards "No target selected" and *Window information* (*Copy all*, *Refresh* with icons), empty state with target icon. Rust: plain column, stacked buttons | 1,2 | `packages/ui-dom/src/tools/window-tools/window-tools-windows.tsx:162` |
| `s-tool-24` | 320×200 | S0 | Tool: **layout ok**, but only because both pictures are the same fixture gradient with no content rows; the ruler frame itself is **NOT VERIFIED** (the old picture shows none either) | nothing (S0; frame NOT VERIFIED) | `packages/ui-dom/src/tools/ruler/ruler-window.tsx:205` |
| `s-tool-25` | 620×820 | S3 | see A7 | F-10 | `packages/ui-dom/src/tools/mouse-highlighter/mouse-highlighter-windows.tsx:40` |
| `s-tool-26` | 900×580 | S3 | two panes: *Formats* card with "0 formats" pill and selected row (accent bar + icon); right *Text* title + "Text / 00 characters", *Refresh* (icon) + *Clear* (**red outline**), mono preview. Rust: one column, *Clear* is a solid **blue** primary | 1,2,4 | `packages/ui-dom/src/tools/clipboard-viewer/clipboard-viewer-window.tsx:47` |
| `s-tool-27` | 320×226 | S2 | title + 2-line subtitle + ×, 5 icon chips in a 3+2 grid (*Grayscale* accent), label "Brightness", spinner. | 1,2,4 | `packages/ui-dom/src/tools/monitor-test/monitor-test-window.tsx:89` |
| `s-tool-28` | 1080×760 | S0 | **Layout ok (tool).** | close already (S0-ok) | `packages/ui-dom/src/tools/network-monitor/network-monitor-window.tsx:44` |

---

### S-11 · Permissions, import wizard and report, OCR languages, update, downloader (6 screens)

**Uses:** K-1, K-4, F-3, F-6.  
**Evidence:** 6 screens. `s-com-09` has no valid picture (the window server kept the prompt frame for ≥ 4 s while `ui.inspect` already held the progress page); its texts equal the old ones, so only its look is open. `s-new-04` see F-6. `s-com-08` blocked by F-3.  
**Rust files:** `features/core/permissions/src/ui/onboarding.rs`, `features/core/settings/src/ui/{wizard,report,backup}.rs`, `features/domain/tools-data/src/ocr/ui`, `features/domain/update/src/ui/render.rs`, `crates/shell/src/app_windows/downloader*`.

**Steps**

1. `s-new-01` permissions (`onboarding.tsx:34`): one bordered card with five rows (icon, name, description, status **pill**, *Open System Settings*), footer *Skip / Continue*, window 640×560 (P-4).
2. `s-new-03` import wizard (`import-wizard.tsx:122`): step pills *Source | What to import | Progress*, checkbox list, footer *Back / Import / Cancel*; opener on step 2 (P-3).
3. `s-new-09` OCR languages (`ocr-packs-window.tsx:60`): header caps, 43 px rows, *Download* column aligned, "Not installed" on one line, scroll bar, footer note; window 620×560.
4. `s-new-04`: F-6. `s-com-08` update (`update-message-window.tsx:31`): after F-3 take the picture and fix what differs (400×300 in the old picture). `s-com-09` downloader progress (`ffmpeg-windows.tsx:88`): K-1 frame, progress bar K-4, footer *Cancel*; capture needs a window-server frame that has settled (P-2).

**Tests (written first, red before the change)**

- UI-S-11-01 `s-new-01`: five rows in the old order, each with a status pill; *Continue* is the primary footer button.
- UI-S-11-02 `s-new-03`: the step pills mark step 2 active; *Back* returns to step 1.
- UI-S-11-03 `s-new-09`: clicking *Download* on an uninstalled pack starts the download (fake), the row shows progress.
- F-3, F-6 tests.

**Verify:** `cargo test -p <crate of the screen>` (tests above, red then green); `cargo xtask e2e --suite layout_parity`; `cargo xtask parity` and read the rows of the ids below; `cargo xtask trace --card UI-S-11`.  
**Done when:** the 6 ids `ok`.

| Screen | Old size | Sev | Expected (old picture) | Steps | `$TS` source |
|---|---|---|---|---|---|
| `s-com-08` | 400×300 | S4 | **no picture** (nothing raises the error window; the update window needs the fake feed, `01` A2/A4) | 4 | `packages/ui-dom/src/update/update-message-window.tsx:31` |
| `s-com-09` | 560×310 | S4 | **Tree only, no picture** (the native window kept showing the prompt for ≥ 4 s while `ui.inspect` already held the progress page). All texts are identical to the old window ("File downloader", "Download ShareX updates and other required files.", "Filename", "Status", "Progress: 0.0% · Download speed: 0 B/s · File size: 0 B / ?"). Layout from the tree: … | 4 | `packages/ui-dom/src/tools/ffmpeg/ffmpeg-windows.tsx:88` |
| `s-new-01` | 640×560 | S2 | title 17 px, one bordered card with 5 rows (icon, name, description, status **pill**, *Open System Settings*), band *Skip \| Continue*. | 1 | `packages/ui-dom/src/onboarding/onboarding.tsx:34` |
| `s-new-03` | 560×464 | S2 | 3 pill steps *Source \| What to import \| Progress*, checkbox list, band *Back \| Import \| Cancel* (shown at step 2). **Rust (640×520):** step 1 as plain text + *Browse…* + *Import a .sxb backup instead*; no step pills, no band. State differs | 2 | `packages/ui-dom/src/settings/import-report/import-wizard.tsx:122` |
| `s-new-04` | 560×648 | S2 | collapsible sections (▼ "Imported (2)", "Skipped (4)", "Inert on this machine (2)", "Accounts to reconnect (1)" with *Reconnect*, "Integrations to re-apply (5)") each in a bordered box, items with detail ("destinations: UploadersConfig.json"), source path shortened ".../ShareX", footer band *Copy report* \| *Close* (primary). | F-6 | `packages/ui-dom/src/settings/import-report/import-report.tsx:53` |
| `s-new-09` | 620×560 | S2 | header caps (LANGUAGE CODE SIZE STATUS), 43 px rows, primary *Download* buttons in one column, scrollbar, footer note. | 3 | `packages/ui-dom/src/tools/ocr/ocr-packs-window.tsx:60` |

---

### S-12 · History (2 screens)

**Uses:** K-4.  
**Evidence:** 2 screens: label "Statistics" where the old says "Stats", file names heavier than the old, the `Advanced` icon differs, thumbnails show the placeholder icon in the grid (check why the fixture thumbnails do not load).  
**Rust files:** `features/domain/history/src/ui/render.rs`.

**Steps**

1. Label "Stats", file name weight 400, the `Advanced` icon from the design (`history-window.tsx:162`), thumbnails drawn from the fixture images (find why the placeholder shows: test first with `ui.inspect`).

**Tests (written first, red before the change)**

- UI-S-12-01 the toolbar label is "Stats"; UI-S-12-02 a history item with a thumbnail file shows a texture node, not the placeholder icon.

**Verify:** `cargo test -p <crate of the screen>` (tests above, red then green); `cargo xtask e2e --suite layout_parity`; `cargo xtask parity` and read the rows of the ids below; `cargo xtask trace --card UI-S-12`.  
**Done when:** the 2 ids `ok`.

| Screen | Old size | Sev | Expected (old picture) | Steps | `$TS` source |
|---|---|---|---|---|---|
| `s-hist-01` | 1300×700 | S0 | **Close.** Rust: label "Statistics" (old "Stats"), file names bold (old 400), different icon on *Advanced*, real dates (old masked) | 1 | `packages/ui-dom/src/history/history-window.tsx:162` |
| `s-hist-02` | 1100×720 | S0 | **Close.** Same cards with a caption bar on top. Rust thumbnails show the placeholder icon where the old shows the picture (the Rust fixture image did not load: verify) | 1 | `packages/ui-dom/src/history/image-history-window.tsx:207` |

---

## S-13 · Sign-off and report

| | |
|---|---|
| **Task** | Prove the 143 screens against the old pictures and report honestly. |
| **Steps** | 1. On a clean worktree at a named commit, an unlocked screen, no other windows: `cargo xtask e2e --suite layout_parity`, then `cargo xtask parity` (never two at once). 2. For every id both themes: `size ok` and `layout ok`; list every id that is not, with the reason. 3. The owner opens `target/parity/sheet.html` (old left, Rust right) for every id and signs it; the tool does not sign. 4. Update `apps/desktop/tests/e2e/E2E-REPORT.md` (rule 10) and `docs/plan/v3/07-layout-audit.md`. 5. `cargo xtask ci`, `cargo xtask trace` with counts; the report per `docs/convention.md` §17.2: per-task table (PASS / FAIL / NOT VERIFIED), failures and fixes, full-suite counts, NOT VERIFIED list with commands. |
| **Evidence required** | the real output of each command; the parity table (`target/parity/report.json` rows) pasted; the red-then-green output of each new test. |
| **Done when** | all 143 ids are `ok` in both themes **and** signed, or each exception is listed with the owner's written acceptance. |

---

## Order and rough size

| Order | Step | Size | Needs |
|---|---|---|---|
| 1 | P-6 decisions D1-D9 (owner), P-1, P-2 | M | owner answers; D7 first |
| 2 | P-3, P-4, P-5 | M | P-1, P-2 |
| 3 | F-3 (fake switches), F-1/F-2 hooks | S | P-5 |
| 4 | K-1, K-2 | L | — |
| 5 | K-3, K-4, K-5, K-6 | L | K-1, K-2 |
| 6 | S-01 → S-03 → S-04 (+ F-7, F-8, F-9) → S-05 → S-06 | L | K-1..K-6 |
| 7 | S-07 (+F-13), S-08, S-09 (+F-4, F-11, F-12, F-14), S-11 (+F-6), S-12, S-02 (+F-5) | L | K |
| 8 | S-10: `tool_frame` once, then 28 windows one commit each | L | K-1..K-6 |
| 9 | K-7 (D6), S-13 | S | all |

## What can go wrong (and what to do)

1. **Screens built before P-2 get untrusted pictures.** The e2e crop of a real screen capture returned wallpaper and other apps' windows for 6 states and private desktop content in my first pass. Do P-2 (after D7) first; until then do not accept a parity row for a state listed in `05` §2.
2. **A parity row can turn `ok` while the screen is still wrong.** The tool compares block boundaries only; it does not see icons, colours, text or weight (e.g. `s-tool-24` is `ok` because both pictures are the same empty gradient). Every card therefore also needs its behaviour/structure test and the owner's look at the side-by-side.
3. **Wrong state.** If the opener shows a different state than the old picture (P-3), the comparison is of two different screens. Check the opener table first.
4. **Changing the reference or the thresholds.** Never edit `docs/old_screenshot/`, never lower the 90 % / 6 px thresholds, never update a Rust-vs-Rust baseline to pass (`docs/plan/v3/06-parity-map-and-next-steps.md`).
5. **Rust-only things that look like gaps but may be decisions:** macOS integration rows, window sizes, the "Toggle shadow" switch and the editor status strip, the emoji font. They are D1-D9; do not decide them inside a task.
6. **Light theme** was compared through tool numbers and spot checks only (`05` §6). The tests must run in both themes.
7. **Kit work growing into a refactor.** Only add a widget or a variant when a listed screen fails without it, and only change the callers that this plan lists.

## What I did not do (read before relying on this plan)

* I implemented nothing and changed no app code or test. The Rust pictures were taken from the running e2e build at commit `e77f4460`.
* Values in the "Expected" columns are the old pictures read by eye (±2 px) and the design CSS copied verbatim; the **acceptance is the tool measurement and the tests, not my numbers**.
* `$TS` default window sizes were read for groups A and B of P-4 (from `dialogs.ts`, `video-tools-windows.ts`, `index.ts`, `pin-windows.ts`, `pipeline.ts`); group C is still open.
* Not tried: ScreenCaptureKit, a covered window, a single-display Mac, Linux/Windows captures; light theme by eye; `s-cap-04`, `s-com-04`, `s-com-05` (real dialog), `s-com-08`, `s-pin-02` have no Rust picture; the ruler frame, the effects bottom bar (A9), "Accounts to reconnect" in the import report, and the recorder windows inside the old FFmpeg prompt are unproven.
* The full list, with the exact command for each item, is `05-method-and-not-verified.md` §6-§7.

## Questions the owner must answer (nothing below is decided by this plan)

D1 sizes · D2 labels from `$TS` i18n · D3 Integration rows · D4 mouse-highlighter form in window and settings · D5 each Rust-only extra · D6 emoji sprites · **D7 the capture method for P-2 (you said not to substitute an approach without approval: the tested one is the CoreGraphics window id; the product-side alternative is ScreenCaptureKit, untested)** · D8 viewer never enlarges · D9 what raises the error window.
