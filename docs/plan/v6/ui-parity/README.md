# v6 · UI parity: Rust app vs old app (report, 2026-12-15)

Nothing was implemented. I ran the Rust app (build `target/e2e/sharex-desktop`, commit `e77f4460`), photographed its
screens, and compared each one with the old app's pictures in `docs/old_screenshot/` (143 screens × dark/light = 286 files).

## Answer in 12 lines

1. **No screen is signed off; 3 of 143 are tool-`ok` in dark, 4 in light** (`s-set-01-proxy`, `s-tool-28`, `s-tool-24`
   — `s-tool-24` only because both pictures are an empty gradient —, light adds `s-set-01-print`). `close`: 3 dark / 2 light.
   `differs`: 97 each theme. Size or layout not ok: 17. Dialog cards inside a window, not measurable yet: 18.
   **No Rust picture: 5** (`s-cap-04`, `s-com-04`, `s-com-05`, `s-com-08`, `s-pin-02`). By-eye severity over the 143:
   **10 close · 35 style · 63 structure · 29 rebuild · 6 missing**.
2. **What is missing (first):** the select dialog (a view exists but nothing raises it); the error window (nothing raises it);
   the update window and scrolling capture "Ready" state (the test switches `SHAREX_E2E_FAKE_UPDATE/CLOCK/SCROLL` are parsed and
   never read); the import report's "Inert on this machine" list (never filled; the Rust importer has no such classification);
   Print options opened from the editor (button does nothing); the Tools flyout rows **Animated GIF maker** and **Index folder**
   (do nothing); the Mouse highlighter form in its window; the editor Start Screen card; Task settings "Task" nav row and
   "Override …" cards; the Checklist FFmpeg row; Hotkey settings human names. Full list: `01-missing.md`.
3. **What is different:** same content, different composition. The old app is built from cards, head tiles, footer bands and
   icon buttons; the Rust windows draw the same fields as bare rows. Root cause found in code: `window_frame`
   (`crates/ui-kit/src/widgets/dialog.rs:189`) gives focus/Esc only, no head or footer, and the tool windows each carry
   their own `widgets.rs` with bare helpers. Detail per screen: `02-differences.md`.
4. **How different:** close = main window and rail, history, pipeline big windows, text upload, the editor (option bar only).
   Rebuild = start screen, about, hotkey settings, quick task menu, toast, file-exists prompt, and 18 of the 28 tool windows.
5. **Window sizes:** 40 screens differ in size; read from the old source, 10 are plain Rust errors (print options, onboarding,
   pin startup, image splitter, colour picker, mouse highlighter, borderless window, file-exists, FFmpeg prompt, select box),
   4 windows were only forced to another size by the old test harness, 7 need an owner decision (`04` §P-4).
6. **What can go wrong (read before starting):** (a) the e2e screenshot call crops the real screen, so windows not on top return
   wallpaper or other apps; I tested a different capture (CoreGraphics window id) and need the owner's decision before the product
   uses it (D7). (b) 132 of the 286 old pictures differ from the pinned git baselines; use `docs/old_screenshot`. (c) A match can be a
   different state (`P-3`). (d) The tool compares block boundaries only; a green row still needs the behaviour test and the owner's look.
   (e) Never relax the thresholds or edit the old pictures.
7. **Plan:** `04-implementation-plan.md`: rules → P (prerequisites, openers, sizes, hooks, 9 owner decisions) → K (7 shared-kit
   steps with exact CSS in `spec/design-kit-rules.md`) → F (15 behaviour gaps) → S-01..S-12 (per group: evidence, steps, tests,
   per-screen table with expected result, steps and old source file) → S-13 sign-off.
8. **Done =** for each id: `cargo xtask parity` says `size ok, layout ok` in both themes, the behaviour test passes, and
   the owner signs the side-by-side sheet. Tests come from the old pictures / old source / design CSS, never from the Rust code.
9. **Not verified:** light theme by eye, the 5 missing pictures, covered-window capture, ScreenCaptureKit, a single-display run,
   group C of the window sizes, exact pixel values: `05-method-and-not-verified.md` §6.
10. **Owner decisions needed:** D1-D9 in `04` §P-6 (window sizes, labels, Integration rows, mouse highlighter form, Rust-only
    extras, emoji, capture method, viewer, error-window trigger).
11. **Start here:** answer D7, then P-1, P-2, then K-1 (dialog frame): it changes about 22 screens at once.
12. Side effect of my runs: `apps/desktop/tests/e2e/E2E-REPORT.md` was rewritten by the layout_parity run (not hand-edited); no commit made.

## Where the work is

| Step | Group | Screens | S0 close | S1 style | S2 structure | S3 rebuild | S4 missing |
|---|---|---|---|---|---|---|---|
| S-01 | Dialogs and prompts | 17 | 1 | 0 | 13 | 1 | 2 |
| S-02 | Main window, rail, flyouts | 4 | 2 | 1 | 1 | 0 | 0 |
| S-03 | Small shell windows (start screen, about, toast, toolbars…) | 10 | 0 | 0 | 5 | 5 | 0 |
| S-04 | Settings and Task settings pages | 40 | 3 | 21 | 16 | 0 | 0 |
| S-05 | Hotkey settings | 1 | 0 | 0 | 0 | 1 | 0 |
| S-06 | Destinations, custom uploader, remote storage, OAuth, response | 6 | 0 | 0 | 5 | 1 | 0 |
| S-07 | Capture and recording | 9 | 0 | 4 | 2 | 2 | 1 |
| S-08 | Pipeline windows | 3 | 0 | 3 | 0 | 0 | 0 |
| S-09 | Editor, effects, viewer, pin, print | 17 | 0 | 6 | 9 | 1 | 1 |
| S-10 | Tool windows | 28 | 2 | 0 | 8 | 18 | 0 |
| S-11 | Permissions, import, OCR, update, downloader | 6 | 0 | 0 | 4 | 0 | 2 |
| S-12 | History | 2 | 2 | 0 | 0 | 0 | 0 |

(S0 = layout same, S1 = styling gaps, S2 = controls/blocks differ, S3 = different layout, S4 = no Rust picture or
missing window. Definitions in `02-differences.md`.)

## Files

| File | What it is |
|---|---|
| `01-missing.md` | What the Rust app does not have or cannot reach, and the components it lacks |
| `02-differences.md` | Per screen: what differs and how, grouped by family |
| `03-measurements.md` | One row per screen: sizes, tool verdict, boundary recall/precision, severity, plan step, links to the pictures |
| `04-implementation-plan.md` | The plan: task cards with evidence, expected result, steps, tests, verify, done-when; per-screen tables |
| `05-method-and-not-verified.md` | What I ran, which pictures came from where, test-method gaps, NOT VERIFIED, re-run commands |
| `spec/design-kit-rules.md` | The design file's CSS rules copied verbatim with line numbers (the spec for the K steps) |
| `evidence/<id>.<theme>.jpg` | 286 side-by-side pictures (old left, Rust right; "NOT CAPTURED" panel for the 5 missing) |
| `driver/` | Scripts that reach each state through the control channel and capture by window id (reference for P-2 / P-3); see `driver/README.md` |
