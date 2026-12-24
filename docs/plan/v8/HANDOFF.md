# v8 handoff, 2026-12-25

Branch `v8/studio`, worktree `~/sharex-v8`, one build folder `~/sharex-v8-target`. Nothing is pushed.

## State
- `TASKS.md` has the state of every card, `REPORT.md` what was tested, run, assumed and left open.
- PARTIAL: K-04 and I-01 (the resting pointer is in the video on macOS 27.3, D11), U-09 (no recording with a real camera), U-11 (the dialog
  of an app without the permission), U-31 (no sound in the preview, new row N-01).
- STUCK: U-06 (macOS 27.3 shows windows that ask to be left out, D11).
- BLOCKED on the owner: U-37 (D7), U-45 (D12), U-46 and U-47 (D11).
- C-03 needs the owner's written yes in `REPORT.md`.
- Open questions: `QUESTIONS.md`.

## How to go on
- Every cargo call: `CARGO_TARGET_DIR=$HOME/sharex-v8-target CARGO_INCREMENTAL=0`.
- E2E for trying things out: also `CARGO_PROFILE_E2E_LTO=off CARGO_PROFILE_E2E_CODEGEN_UNITS=16`. The normal E2E profile links the app twice
  with full optimisation and needs about 10 minutes for that; use it for the last run only.
- Do not change sources while an E2E build runs.
- Pictures of the Studio window: `screencapture -l`, with part of the window uncovered. `ui.screenshot` does not work for it, and the app
  does not draw a window that is fully covered.
