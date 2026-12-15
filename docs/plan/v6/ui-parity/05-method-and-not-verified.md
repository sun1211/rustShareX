# 05 · How this was measured, what is not proven, and what to run

Rule of this file: **tested** = I ran it and have the output; **assumed** = I believe it but did not prove it; **open** =
nobody knows yet. Nothing in `01`-`04` is "assumed" unless it says so.

## 1. What I ran (evidence)

| Item | Value |
|---|---|
| Repository | `shareX_Rust`, branch `rust_migrate`, commit `e77f4460` (working tree = that commit + untracked docs) |
| Build | `target/e2e/sharex-desktop` (e2e feature build) |
| Machine | Mac, main display 2560×1440 (scale 1×) + rotated second display 1080×1920 at (-1080,-284); screen unlocked |
| Date | 2026-12-15 |
| Reference | `docs/old_screenshot/`: 286 PNG = 143 screens × dark/light |
| Capture suite | `cargo xtask e2e --suite layout_parity` → **67 passed, 0 failed, 343.67 s**, 66 states written to `target/parity/rust/` |
| My driver | `driver/` (Python over the control channel); photographed the states the suite does not open (70 screens, whole-window crops through `app.windowshot`) |
| Window-id capture | `driver/extcap.py` + `driver/winlist.swift`: opens a state with the driver, lists the app's windows with CoreGraphics (`CGWindowListCopyWindowInfo`) and photographs **one window by its id** with `screencapture -l <id>` (title bar cropped). Used for 11 screens (§2) |
| Measurement | `cargo xtask parity` (run 21:26) → `target/parity/report.json`; totals in `03-measurements.md` |
| Side-by-side | 286 composites in `evidence/` (old left, Rust right) |
| By eye | I compared old and Rust pictures of ~135 of the 143 screens in dark; light only through the tool numbers and spot checks |

**Result: 0 of 143 screens meet the pass rule** (`docs/plan/v3/07-layout-audit.md`, which also needs the owner's signature;
none is signed). Tool verdict `size ok, layout ok`: dark `s-set-01-proxy`, `s-tool-24` (trivial, see §6), `s-tool-28`;
light `s-set-01-print`, `s-set-01-proxy`, `s-tool-24`, `s-tool-28`. `close`: dark `s-cap-01`, `s-shell-11`, `s-upl-04`;
light `s-cap-01`, `s-upl-04`.

## 2. Which Rust pictures came from where

- **Suite** (57 screens): `s-cap-01`, `s-ed-01`, `s-hist-01/02`, `s-pipe-01/02/03`, `s-set-01*` (except `s-set-01a`), `s-set-02-*` pages, `s-shell-01`, `s-shell-06`, `s-shell-09`, `s-tool-01 03 04 05 06 07 08 09 11 12 19 20 28`, `s-upl-04`.
- **My driver, screen crop** (70): dialogs and prompts, editor sub-dialogs, effects, pin, recording, permissions, import wizard, OCR, destination, custom uploader, `s-set-02`, `s-set-02a-d`, `s-set-01a`, `s-set-03`, `s-shell-02 03 05 07 08 10 11 12 13`, `s-tool-02 10 13 14 15 16 17 18 22 23 25 26 27` (list in `driver/states.py`).
- **Window-id capture** (11): `s-com-07`, `s-tool-24`, `s-dest-07`, `s-cap-03`, `s-cap-02`, `s-view-01`, `s-new-06`, `s-tool-21`, `s-dest-02`, `s-dest-05`, `s-new-04` (openers in `driver/states_ext.py`: Print options by `print.edit_settings`; indexer by `tools.indexer.open`; response window from a real finished upload to a local HTTP server on `127.0.0.1` through a custom uploader; OAuth window by Google Drive *Connect* after `settings.set uploaders GoogleDriveOAuth2Info`; import report by `platform.fake.dialogs.answer {kind: folder}` on a hand-written source folder; FFmpeg prompt with an empty `PATH` and `recording.screen_custom_region`).
- Both the suite and the driver use the same screenshot call, so they have the same limits (§4 item 1).

## 3. Screens with no Rust picture (5) and why

| Id | Reason | How I know |
|---|---|---|
| `s-cap-04` scroll border | needs a running scroll capture; the fake scroll switch `SHAREX_E2E_FAKE_SCROLL` is parsed but never read, and a real scroll would move a window on this machine, so I did not run it | `grep -rn "fake_scroll" --include=*.rs .` → only `apps/desktop/src/e2e_fakes.rs` |
| `s-com-04` error window | nothing in the app raises it | `grep -rln ErrorWindowRequest --include=*.rs crates features apps` → only `crates/shell/src/prompts*.rs` + tests |
| `s-com-08` update window | `SHAREX_E2E_FAKE_UPDATE` / `SHAREX_E2E_FAKE_CLOCK` parsed, never read | same grep with `fake_update`, `fake_clock` |
| `s-com-09` downloader progress | `ui.inspect` held the progress page, but the native window kept showing the prompt frame for ≥ 4 s (8 pictures, 0.5 s apart); the first picture was a blank grey frame. Compared by tree instead (`02` §1). Whether this is a defect in the app (no repaint after the page change) or a harness artefact is **open** | timeline of 8 window pictures + `ui.inspect` |
| `s-pin-02` pin | the pin opens at (2326, 1482) on this display layout, below the 2560×1440 display; `screencapture -l` answers "could not create image from window" | `winlist.swift` output |

## 4. Test-method gaps found (they would let a wrong UI pass)

1. **`app.windowshot` is a screen crop.** `apps/desktop/src/e2e.rs:168`: "eframe cannot read back an immediate viewport, so the
   window's content rectangle is cropped out of a real screen capture". Any window on top of it, the wallpaper, or the
   developer's own apps end up in the picture. In this run it returned the wallpaper or another app's window for 6
   states; my first ruler picture contained the editor on my desktop (deleted, never saved in the repo). A screen
   crop of a transparent overlay (ruler, colour picker) also shows the real desktop unless the fake capture fixture is on.
2. **Rust is compared with Rust.** `visual_editor`, `visual_shell` and the layout suite keep Rust baselines
   (`apps/desktop/tests/e2e/visual/`); they prove "unchanged", not "same as the old app". The only Electron comparison is
   `cargo xtask parity`, and it read the wrong pictures (P-1).
3. **Pinned baselines ≠ the owner's pictures.** 132 of the 286 files in `docs/old_screenshot` differ from
   `6f1119d1:apps/desktop/e2e/visual/mac/*` (e.g. `s-cap-02` 300×200 vs 400×300). The tool extracts the pinned ones
   unless the file already exists in `target/parity/electron/`.
4. **Scale guessed.** The tool guessed 2× for 4 states on this 1× Mac; I corrected 4 sidecars by hand.
5. **Wrong state.** Several openers do not reach the state in the old picture (`s-cap-03` Capturing vs Ready, `s-dest-07` no
   account, `s-view-01` one image vs two, `s-set-02*`, `s-fx-01`, `s-ed-07a`, …; table in P-3), so even a pixel match would be a different screen.
6. **Element pictures.** 18 old pictures are a dialog card; the Rust picture is a whole window; the tool returns "not
   measured" (36 pictures).
7. **Forced window sizes.** The old harness resized some windows. After reading the `$TS` size tables (`dialogs.ts` `DIALOG_SIZES`, `video-tools-windows.ts`, `index.ts`, `pin-windows.ts`, `pipeline.ts`): 10 Rust sizes are plain errors, 4 old pictures were harness-forced, 7 kinds are still unsettled (plan `04` §P-4 groups A, B, C). 40 of the 143 screens differ in size; 18 of those are cards inside a window (P-2).
8. **Fake switches that do nothing.** `SHAREX_E2E_FAKE_UPDATE`, `_FAKE_CLOCK`, `_FAKE_SCROLL` are parsed and never used (§3).
9. **Capture hygiene.** `docs/screenshot/dark-settings.png` and `dark-about.png` contain a leftover 224×124 pin window; 31 of the
   42 dark pictures there are just the main window; the folder is not a parity source. `docs/plan/v3/06-parity-map-and-next-steps.md` §4.2 is stale.
10. **Stale test message.** `editor_start_and_dialogs.rs:649` says Print options is "not built"; it exists.
11. **E2E display.** A 1080-wide portrait display makes wide-window E2E fail (memory note "E2E machine"); judge E2E from a clean tree on an unlocked screen.

## 5. What I changed in the repository

- **Nothing in application code or tests.**
- `apps/desktop/tests/e2e/E2E-REPORT.md` was rewritten by `cargo xtask e2e --suite layout_parity` (CLAUDE.md rule 10); 134 changed lines, layout suite only. Review before committing.
- New: `docs/plan/v6/ui-parity/` (report, `evidence/`, `driver/`, `spec/`). Not committed.
- Build output only: `target/parity/`, `target/e2e/`.
- I started a tiny HTTP server on `127.0.0.1` (random port) per run for the response and downloader states; it ends with the script. No outside network was used by my scripts. A held download state was reached with `SHAREX_E2E_UPLOAD_SERVER` pointing at that local server, so FFmpeg was **not** downloaded.

## 6. NOT VERIFIED and corrections

| Claim | Status | Command / action |
|---|---|---|
| Light theme by eye | assumed from tool numbers and spot checks | open `evidence/<id>.light.jpg`; `cargo xtask parity` |
| Exact pixel values in `02` | read from pictures (±2 px) | exact kit values are quoted from the design CSS in `spec/design-kit-rules.md`; per-screen acceptance is the tool |
| `s-tool-24` ruler | tool "ok" only because both pictures are the same gradient | with the ruler frame visible: set the old ruler start state and re-capture |
| A9 effects bottom bar (4 buttons) | Add menu was open in my picture | open `effects`, close the menu, `ui.inspect`, count `fx-*` buttons |
| Window sizes of group C (OCR languages, import wizard/report, recorder bars, actions strip, quick task menu, toast, OAuth listener) | the `$TS` default was not found by my search; the old picture may be content-sized or include transparent area | see the "Where to read" column of plan `04` §P-4 group C. (`quick-task-editor` is settled: `$TS` default 760×640 = Rust, `index.ts:1216`.) |
| Window-id capture works when the window is covered | **open**: my 10 successful shots were of windows on top | cover the window with another app and run `driver/extcap.py` |
| `screencapture -l` inside the product | it is a CLI; the product rule says OS access only through `crates/platform`, so P-2 needs a platform call (CoreGraphics / ScreenCaptureKit); ScreenCaptureKit itself is untried | prototype `capture_window` on one window |
| Pin off-screen (A19) on one display | open | run `pin.run` on a 1-display Mac |
| `s-com-09` stale frame (defect or harness) | open | in a real run press *Download* and watch the window; `ui.screenshot` cannot read a secondary window (`crates/control/src/bridge.rs`) |
| Import report *Accounts to reconnect* in Rust | open | import a real ShareX folder with `ImgurOAuth2Info` (`flows.rs:538`) |
| FFmpeg prompt shows recorder windows in the old app too | open | read `$TS` `recording-service` for the order of windows |
| Pass rule signed by the owner | needs a person | S-13 |

**Corrections made in this round to statements of the first version:** (1) `02` / `01` said the colour picker card might be
missing (listed as NOT VERIFIED) - it exists (picture taken); (2) `02` §2, §7, §9 said the Tools flyout, About, Pin options
and OCR list "do not scroll / are clipped" - they scroll with the wheel (tested with `ui.wheel`), the **visible scroll bar**
is what is missing; (3) `01` A3 / A5 / A16 and `02` listed Print options, the indexer, the OAuth window, the response window,
the import report and the FFmpeg prompt as "not captured / not attempted" - they were reached and compared in this round;
(4) the first plan said "ScreenCaptureKit is the capture method" without a test - what is tested is the window-id capture
(§1), ScreenCaptureKit is still untried. Two suspicions were **dropped after checking**: the FFmpeg prompt wording
(identical to the old app's string) and the Settings card width (same in both apps).

## 7. Re-run everything (clean tree, unlocked screen, no other windows)

```sh
cargo xtask e2e --suite layout_parity        # ~6 min: target/parity/rust/<id>.<theme>.png + .json
cargo xtask parity                           # ~4.5 min: target/parity/report.json and sheet.html
export SHAREX_REPO=$PWD PARITY_OUT=$PWD/target/parity/driver
python3 docs/plan/v6/ui-parity/driver/run.py s-com-01 s-set-03          # screen-crop driver, one or more ids
python3 docs/plan/v6/ui-parity/driver/extcap.py s-com-07 '{"name":"Print options"}'   # window-id capture (needs `swift`)
```

Until P-1 lands, copy `docs/old_screenshot/*.png` into `target/parity/electron/` before `cargo xtask parity` (the tool
only extracts the pinned pictures when the file is missing there). Never run two `cargo xtask parity` at once (both write `target/parity/report.json`).
