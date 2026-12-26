# ShareX (Rust) · Linux review, 2026-12-26 04:41 UTC

Commit reviewed: `e05ab748`. **Linux only**; Windows and macOS are on hold. The review changed no app code; **afterwards L1 and L2 (capture loss) were
fixed**, see [05-capture-loss-fix.md](05-capture-loss-fix.md), and later L3 (exit warning), see
[06-exit-warning-fix.md](06-exit-warning-fix.md). The answers below are from before the fixes.

## Short answer

| Question | Answer |
|---|---|
| Is the structure good? | Yes. All structure checks pass. Some documents are out of date |
| Is the logic safe? | Mostly, but **a capture can be lost when saving fails or is skipped** |
| Does the Linux app work? | Mostly. 5,831 tests passed, 3 failed because of the test machine. E2E: 1 case fails here and on GitHub, 1 more only on GitHub; 7 SFTP cases could not run here but pass on GitHub |
| Is it fast and light? | Yes while waiting (16.6 MB, 0 % processor). The program file is over its size limit |

## Fix first

1. ~~A failed save leaves the capture only in memory~~ (L1, **fixed**).
2. ~~"Skip existing file" plus upload saves and uploads nothing~~ (L2, **fixed**).
3. ~~Exit does not warn about running or waiting tasks~~ (L3, **fixed**).
4. **Wayland has no guard against recording** (L4; effect not verified).
5. **README clones another repository** ([01-structure.md](01-structure.md), S1).

## Tasks

| # | Task | Status | Report |
|---|---|---|---|
| T1 | Evaluate the structure | DONE | [01-structure.md](01-structure.md) |
| T2 | Evaluate the logic | DONE (areas not read are listed there) | [02-logic.md](02-logic.md) |
| T3 | Make sure the Linux app is not broken | **BLOCKED in part**: nothing changed in the app, but 7 SFTP E2E cases could not run here (they pass on GitHub CI); 2 E2E cases fail | [03-linux-health.md](03-linux-health.md) |
| T4 | Benchmarks: memory, processor, idle, active | **BLOCKED in part**: everything measured except screen recording | [04-performance.md](04-performance.md) |
| T5 | Report in a new dated folder | DONE | this folder |

## Open question

Your request ends with "to reports evetythings, F". The text after "F" seems cut off. Nothing was done for it.
