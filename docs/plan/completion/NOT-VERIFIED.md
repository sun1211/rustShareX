# NOT VERIFIED register

Points that were built but could not be proven on the machine that built them. Each row has the exact command or
manual step and an owner. Remove a row only after it is run and the result is recorded in the card's handoff and in
`apps/desktop/tests/e2e/E2E-REPORT.md` (when it is an e2e case). Source: `docs/plan/migrations_rust/handoffs/<card>.md`.

| Step / card | Point | How to verify | Owner |
|---|---|---|---|
| B-22 R6-01 | Manual visual comparison of the editor with `$TS` | `cargo run -p sharex-desktop`, run the ImageEditor job, screenshot, compare with the `$TS` editor | B-52 (visual parity sign-off, OI-B3) |
| B-22 R6-01 | Editor performance budget (issue 001) | write `benches/` then `cargo bench -p sx-feature-editor` | B-28 or a perf pass |
| B-23 R6-02 | Persisting the customised toolbar to settings | not wired (`EditorWindow::saved_toolbar()` only); add a persistence test | follow-up |
| B-23 R6-02 | Crop overlay drawing, shadow popup UI, colour-emoji pixels, host font list | manual in the editor, compare with `$TS` | B-52 |
| B-24 R6-03 | Operations/effects preview timing in a debug build | release number only (56 ms at 1080p): `cargo test -p sx-feature-editor --release` | B-28 |
| B-25 R6-04 | Annotate round trip in the running app | extend `cargo xtask e2e --suite pipeline_capture_flags` with an editor step (today only the catalog flow `fs14_editor` covers it) | B-28 |
| B-25 R6-04 | Native save / open dialogs, print, URL download over the network | manual on each OS | D lane (owner machines) |
| B-25 R6-04 | Upload from the editor (only logs: the upload feature has no "upload a picture" command) | implement after C-15, then an e2e case | C-15 / B-29 |
| B-25 R6-04 | Background panel live canvas preview, recent files persistence, after-capture beautify hook | manual / new tests | follow-up |
| B-26 R6-05 | Manual comparison of the effects window with `$TS` | `cargo run -p sharex-desktop`, run ImageEffects job, screenshot | B-52 |
| B-26 R6-05 | Preview runs on the UI thread after a 100 ms debounce; window size 1000x700 not 1180x760 | manual | B-52 |
| B-27 R6-06 | Real OS borderless / always-on-top / transparency / dragging of pin windows | `cargo xtask e2e --suite pin_to_screen` plus manual on each OS | D lane |
| B-27 R6-06 | Viewer wheel / zoom / focus-loss in e2e (only open and close are driven) | B-28 e2e cases | B-28 |
| B-27 R6-06 | Several simultaneous pin windows (newest only today); task-menu "pin" action and the two toast e2e cases (still `#[ignore]`) | after the toast in B-30 | B-30 |
| B-22..B-27 | Windows and Linux e2e runs | `cargo xtask e2e --suite <name>` on each OS | D lane |
| B-22..B-27 | Red phase not captured for: `bars_ui`, `pickers`, `options_bar`, `fs14_editor`, effects headless code, viewer UI, `pin_pipeline`, `ui_states`, `clipboard_menu` | cannot be recovered; the later cases keep their own red phase | note only |

## Visual parity with `$TS` (open, reported 2026-11-29)

- Cause: baselines were generated from this app, never compared with `$TS` (`git show 6f1119d1:apps/desktop/e2e/visual/mac/<id>.dark.png`).
- Fixed: the theme mode now overrides the OS preference (`Theme::apply`), so the app no longer paints light fills on a light-mode Mac.
- Still different: editor floating toolbar/options/bottom pills and dotted-grid canvas (S-ED-01); main window hotkeys page, nav icons, spacing (S-SHELL-01); other screens unchecked.
- Next: per-screen pass against the `$TS` PNGs, then a diff gate against them. Command: `cargo xtask e2e --suite visual_shell --suite visual_editor`.

### Design parity pass 1 (shell + editor chrome), 2026-11-29

- Done: shell title bar/nav/hotkeys panel and Tools popover; editor floating bars and dotted canvas. See `handoffs/design-parity.md`.
- NOT VERIFIED: the last full `cargo xtask ci` failed only in `visual_editor` (8 cases) because a macOS screen-recording permission prompt ("Visual Studio Code ... bypass the system private window picker") covered the app in the shots; `image_viewer_cases` passed on rerun. Dismiss the prompt yourself, then run `cargo xtask e2e --suite visual_editor --suite visual_shell` and `cargo xtask ci`.
- Still different from `$TS`: editor options-bar controls and status bar, S-ED-02..08, S-FX, S-PIN, S-VIEW (baselines regenerated, not compared); hotkey chips show D1..D5 vs `$TS` D0.
