# Design parity: shell and editor

Reference: `$TS` PNGs (`git show 6f1119d1:apps/desktop/e2e/visual/mac/<id>.dark.png`). Not committed.

## Done

| Screen | Before | After |
|---|---|---|
| S-SHELL-01 main window | plain nav, wrong icons, empty-state panel | 38 px custom title bar (theme + pin left, ShareX centred, accent logo right); 236 px nav with per-item icons, chevrons on submenus and 2 px rules between groups; "ShareX hotkeys" heading block and one row per configured hotkey (status icon, key chips, action) |
| S-SHELL-03 Tools flyout | list popup | 640 px popover: title, "Edit tools" button, uppercase category captions, two columns of accent-icon tools, scrolls |
| S-ED-01 editor | full-width strips, combo boxes, leaked tooltip text | dotted-grid canvas under floating rounded pills (toolbar, options, bottom bar); the shadow toggle shows only "Toggle shadow" and the rest is its hover text |

Shared widgets (`crates/ui-kit/src/widgets`): `rule`, `icon_tile`, `logo_badge`, `heading_block`, `icon_button_sized`,
`floating_bar` (measures in a hidden pass so the first drawn frame is already centred), dotted grid in `image_canvas`.
The main window gets its hotkey rows from `MainWindow::with_hotkeys` (wired in `apps/desktop/src/app.rs`).
`e2e-client::editor::resize` now draws one more frame after a resize: centred bars move with the window, and a click
read from the older layout missed.

## Remaining differences

- Editor: the status bar is still drawn (the original has none); the toolbar pill is wider (button spacing); the
  options bar uses the existing select/swatch controls, not the original chip/size/line-style/radius controls;
  S-ED-02..08 dialogs and panels were only regenerated, not compared one by one.
- S-FX, S-PIN, S-VIEW were not compared with `$TS`; baselines were regenerated only.
- Tools flyout "Edit tools" only toggles the button; the show/hide switches and hidden-tools wiring are missing.
- Hotkey chips show the OS defaults (D1.. on macOS), the `$TS` fixture shows D0.
- `cargo xtask ui-rule` still reports `crates/ui-kit/src/theme/mod.rs:68` (not touched by this change).

## Verification

- `UPDATE_BASELINES=all cargo xtask e2e --suite visual_shell --suite visual_editor`: 3 + 8 passed.
- e2e: shell_main_window, shell_tray_menu, main_window, cov_d_main_window, shell_app_windows, editor_toolbars,
  editor_tools, editor_window, editor_canvas, editor_effects, editor_background, editor_start, cov_e_editor_canvas,
  cov_e_editor_panels, editor_tool_matrix, editor_annotations: all passed, 0 failed.
- `cargo test -p sx-ui-kit -p sx-feature-main-window -p sx-feature-editor --all-features`: 312 passed, 0 failed.
- `cargo xtask layers`, `i18n`, `comments`: ok. Clippy on the touched crates: clean.
- Not run: the other `editor_*`/`cov_*` e2e suites, visual_settings, visual_pipeline, `cargo xtask ci`.
