# Windows review: summary

Date: 2026-12-26. Branch `windows/review-and-refine`. macOS and Linux were out of scope.

## Task status

| Task | Status |
|---|---|
| New branch, one commit per task | done |
| Review of the Windows implementation ([01](01-code-review.md)) | done; items marked `review` were not re-checked |
| Build, checks, unit and integration tests ([02](02-tests-and-checks.md)) | done; 66 tests fail (65 after one fix, plus 1 flaky) |
| Performance testing ([03](03-resource-and-performance.md)) | done; the gate fails against macOS values |
| Resource consumption ([03](03-resource-and-performance.md)) | **partly**: measured before the fixes, screen lock state unknown, not re-measured |
| End-to-end tests ([04](04-e2e.md)) | **not done**: 2 of 147 suites |
| Refine for Windows without breaking other systems | **partly**: see below; macOS and Linux not compiled |

## Fixed

| Review item | Fix | Proof |
|---|---|---|
| W01 capture lost on FAT32/exFAT | create the file directly when a hard link is refused | test fails, then passes; the refusal is simulated, no FAT32 drive here |
| W02 console window with the app | release build is a window program | release program: subsystem 3, then 2 |
| W03 console windows of child programs | child programs get none | **not verified** at run time |
| W04 browser host starts a wrong name | starts `sharex-desktop.exe`, else `ShareX.exe` | test fails, then passes |
| W06 minimized window not restored | restore before focus | real app: stayed minimized, then restored |
| W09 `%Desktop%` not defined | use `USERPROFILE` | test fails, then passes |
| W10 left click also opens the tray menu | menu on right click only | **not verified**: click the tray icon |
| W11 one accented letter drops the policies | read the output leniently | test fails, then passes; the accented text itself is still garbled |
| W12 "Show in Explorer" | quote only the path, ignore exit code | real Explorer: old form opened Documents, new form the right folder |
| W14 stopping an ended process fails | treat it as done | test fails, then passes |
| T01, T02, T04, T05 and the e2e hang | tooling runs on Windows | see [02](02-tests-and-checks.md), [04](04-e2e.md) |

## Open, most important first

1. **Slow start and high memory.** OpenGL gives 0.34 s instead of 1.8 s and 68 MB committed instead of 462 MB. Needs a fallback and
   a check of rendering and see-through windows.
2. **Full e2e run.**
3. **65 tests fail on Windows**, mostly expected `/` where Windows has `\`. Changing expected values needs the owner's approval.
4. **Product items not fixed:** W05 (see-through, not conclusively checked), W07 and W08 (recording Win and Print Screen hotkeys),
   W13 (single-instance pipe shared between users), W15 to W18, W19 (a PowerShell per sound), W20, W22.
5. **Not available on Windows:** run at login, shell menu, Send To, file associations, browser-extension registration.
6. **Already failing before this branch:** `settings-readers`; `orig-check` and `trace` need commit `6f1119d1`.
7. A second start with `-ScreenRecorderCustomRegion` showed no window in the release app. Cause not investigated.
