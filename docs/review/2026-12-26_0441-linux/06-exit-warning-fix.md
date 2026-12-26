# Fix of the missing exit warning (L3)

Date: 2026-12-26 (UTC). Linux. Spec: `docs/architect.md` §9.12, "running tasks … → `NeedsForce` → shell prompt".

## What the app does now

Exit from the tray, the app menu or the `ExitShareX` job, while a task is queued, running or waiting for you, asks:
"Tasks are still running or changes are unsaved. Do you want to continue anyway?" (existing translated text).
**Yes** exits. **No** (the default) keeps the app and its tasks. A second Exit adds no second question.

Unchanged: the recording question comes first; `-AutoClose` and OS session end do not ask; the old TypeScript app
did not ask, so this is a marked deviation in `docs/flow/01-app-lifecycle.md`.

Code: `apps/desktop/src/shell_jobs.rs` (`exit_step`), `apps/desktop/src/app.rs` (`request_exit`, `answer_exit_question`).

## Evidence

| Criterion | Method | Result | Verdict |
|---|---|---|---|
| Waiting task: asks, No keeps app and task, asks again, Yes quits | `app_shell_jobs.rs` | Failed before ("the app quit without asking"), passes after | PASS |
| Exit twice asks once; an ended task does not ask | `app_shell_jobs.rs` | 7 passed | PASS |
| Real app hidden in the tray: question opens, No stays, Yes ends with code 0 | E2E `exit_with_a_waiting_capture_asks_and_only_yes_ends_the_app` | Fails without the fix, passes with it | PASS |
| Lint, comments | `cargo clippy … -D warnings`, `cargo xtask comments` | clean | PASS |
| Whole workspace | `cargo test --workspace --no-fail-fast` | 5,840 passed, 1 failed (`a_path_that_cannot_be_deleted…`, tests run as root), 11 ignored | see left |
| Exit and dialog E2E files | `cargo xtask e2e` on 8 suites | 149 passed/ignored cases, 1 failed: `ui_lifecycle::open_then_close…`, failing before these fixes too | see left |

One earlier run of `app_lifecycle` failed a timing case (`both_overlay_windows_of_two_displays…`, first frame 265 ms
after the grab). It passed 6 of 6 runs alone, with and without the fix, and in the next full run of that file.

## Not verified

- The other E2E files were not rerun after this change.
- On a real desktop: start a capture that opens the after-capture window, then choose Exit in the tray.
- Windows and macOS (on hold; the code is shared).

## Not covered

The question is about tasks only. An image open in the editor outside a task is not checked.
