# Reference driver (not part of the build)

Python scripts used to open every window of the Rust app through the control channel and photograph it, to
compare with `docs/old_screenshot/`. They show, for each screen id, **the exact commands and payloads that reach the
same state as the old picture**. Port the payloads into `crates/e2e-client` helpers (plan step P-3); do not keep the Python.

- `lib.py`: `App` launches `target/e2e/sharex-desktop` with a temporary personal folder, a random control port and token
  (`docs/control-protocol.md`), and has `call`, `click`, `fill`, `resize`, `set_setting`, `theme`, `shot`, `capture`.
  `shot` rejects pictures that are mostly desktop wallpaper (the `app.windowshot` problem, plan step P-2).
- `states.py`: one opener per screen id (`@state("s-com-01")`), with the launch kind (plain, mock server, overlay,
  fake FFmpeg, fake windows, permissions, update, start screen, no FFmpeg).
- `run.py <id…|all>`: one app launch per state; writes `<id>.<theme>.png` and a `.json` sidecar to `$PARITY_OUT`.

Needs `python3` with Pillow, a built e2e app (`cargo xtask e2e` builds it), and an unlocked screen. Run with
`SHAREX_REPO=<repo root>` if the folder was moved. Known open issues are in `../05-method-and-not-verified.md`.

## Window-id capture (the method tested for plan step P-2; needs the owner's decision D7 before the product uses it)

- `winlist.swift`: lists the windows of a process through CoreGraphics (`CGWindowListCopyWindowInfo`): id, name, layer, on-screen, bounds.
- `extcap.py <sid> '{"name":"...","titlebar":false,"launch":"mock","notheme":true}' [--list]`: launches the e2e app, opens the
  window with the opener of `states_ext.py`, finds its `CGWindowID` through `winlist.swift`, and captures that window alone
  with `screencapture -x -o -l <id>`; the 32 px title bar of layer-0 windows is cropped. Use `launch: "mock"` (fixture
  gradient) so no real desktop content can appear. Result in `$PARITY_OUT` (default `./out`).
- `states_ext.py`: the openers of the 11 states added with this method (`s-new-06`, `s-tool-21`, `s-dest-02`, `s-dest-05`, `s-new-04`,
  `s-com-09`, `s-cap-03`, `s-shell-06`, …) with their exact payloads (OAuth settings, local HTTP server for the response window, the
  hand-written import folder with `platform.fake.dialogs.answer {kind:"folder"}`).
- `compose.py`: builds the side-by-side pictures (old left, Rust right) used in `../evidence/`.

Limits (all in `../05-method-and-not-verified.md`): worked for windows on top (10 of 11); failed for a window placed off-screen
(`s-pin-02`); not tried for a covered window; macOS only; ScreenCaptureKit not tried.
