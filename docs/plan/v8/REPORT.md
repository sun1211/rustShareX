# Plan v8 · Report

One section per card: what was tested, what was assumed, what is open.

## Deviations from the plan text

- Base commit is `0a66c357`, not `b2975fc5`: the named commit has neither this plan nor the own frame loop (ADR 0024).
- The ADR is 0025 and the deviation is X19: 0024 and X14 to X18 were taken after the plan was written.
- `cargo xtask ci` cannot be green on this Mac: 12 E2E tests failed before v8 (`logs/baseline.txt`). A card is held to
  "no failure outside that list".

## P-01 · Worktree, branch and baseline

- **Tested:** build PASS; workspace 5493 passed, 0 failed; E2E 1119 passed, 12 failed; the app starts and shows its window.
- **Assumed:** the size and position failures come from the 1080 px wide display (the tests report 1080 where they want 1120 and 1300).
- **Open:** tray icon on screen NOT VERIFIED (hidden by a menu bar manager).

## P-02 · Studio fixtures

- **Tested:** `cargo xtask fixtures --check` red without the MANIFEST rows, green with them; `ffprobe` shows 1 video and 2 audio
  streams in `screen-720p30-10s.mkv`; the frame at 2 s was viewed and reads `00:00:02.000` / `60`.
- **Deviation:** the counter comes from `testsrc2`, not `drawtext` (this FFmpeg build does not have that filter).
- **Open:** nothing.
