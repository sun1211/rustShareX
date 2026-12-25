# v8 final report and log

Started 2026-12-25. Branch `v8/studio`. Details of every card: `REPORT.md`; state of every card: `TASKS.md`.

## Approval of the owner (2026-12-25)

> for your task, just update , report, log as md file in shareX_Rust/docs/plan/v8, approve to complete all now

Read as: yes to the open tasks of the list given just before, with the recommended answers, and yes to C-03. It does not make anything tested that was
not tested: U-09 (real camera) and U-11 (permission dialog) stay NOT VERIFIED until the owner runs them, U-47 waits for a Linux machine.

## Log

| # | Task | State | Evidence |
|---|---|---|---|
| 1 | Sound of imported Recordly projects (Q-IMPORT-SOUND) | done | 3 tests with real FFmpeg, `logs/U-45-sound-break-it.txt`; not tried with a project written by Recordly itself |
| 2 | macOS app: `cargo xtask package` (part of R9-11) | done | started by macOS from the finished `ShareX.app`, `logs/R9-11-app-run.txt`; signed for this Mac only |
| 3 | README for the release, developer part moved to `docs/development.md` | done | pictures taken from the running app |
| 4 | Merge into `rust_migrate` | done | fast-forward, not pushed |
| 5 | All E2E suites again on the final code | not run | the owner asked not to run the app again (2026-12-25) |

## Found on the way

Icons that are used in two sizes (Hotkey settings, Capture, the logo) can be missing in the main window while a second window is open: 6 of 7
starts of `ShareX.app`. Cause: egui counts the frames of each window by itself but compares them when it drops unused icons. Older than v8.
