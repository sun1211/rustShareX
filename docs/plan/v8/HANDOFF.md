# v8 handoff, 2026-12-25

Branch `v8/studio`, worktree `~/sharex-v8`, one build folder `~/sharex-v8-target`. Nothing is pushed.

## State
- `TASKS.md` has the state of every card, `REPORT.md` what was tested, run, assumed and left open.
- PARTIAL: U-09 (no recording with a real camera), U-11 (the dialog of an app without the permission), C-02 (`cargo xtask ci` was red before v8 as well).
- BLOCKED: U-47 (Wayland: new dependencies and a Linux machine).
- macOS: run `cargo xtask whisper` after the release build, or captions need an installed `whisper-cli`. The packaging card R9-11 has to copy it.
- Everything ran on macOS only. Windows and Linux are NOT VERIFIED for every card.
- C-03 needs the owner's written yes in `REPORT.md`.
- Open questions: `QUESTIONS.md`.

## How to go on
- Every cargo call: `CARGO_TARGET_DIR=$HOME/sharex-v8-target CARGO_INCREMENTAL=0`.
- E2E for trying things out: also `CARGO_PROFILE_E2E_LTO=off CARGO_PROFILE_E2E_CODEGEN_UNITS=16`. The normal E2E profile links the app twice
  with full optimisation and needs about 10 minutes for that; use it for the last run only.
- Do not change sources while an E2E build runs.
- The live test of U-37 needs `SHAREX_TEST_WHISPER` (a `whisper-cli`) and `SHAREX_TEST_WHISPER_MODEL` (`ggml-base.bin`); without them it says
  that it was skipped.
- Pictures of the Studio window: `screencapture -l`, with part of the window uncovered. `ui.screenshot` does not work for it, and the app
  does not draw a window that is fully covered.

## Open after the closing run
- Red before v8 and still red: the growth test of `ui_lifecycle`, a picture of the pinned window (`s_pin_01`). Two window size tests fail when only a display 1080 wide is connected and pass on a wider one.
- Now and then red: `the_paused_network_monitor_draws_no_frames` (cause not known), `the_clips_panel_finds_inserts_and_removes` on a very busy machine.
- Resource limits not met (`logs/resource-report.md`): start to tray 223 ms (200), app program 45.3 MB (38; 42.5 before v8).
- `cargo xtask resource --report` measures all of this again.
