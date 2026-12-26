# Fix of the two capture-loss bugs (L1, L2)

Date: 2026-12-26 (UTC). Linux. Rule followed: `docs/convention.md` §11.4, "persist the encoded file first … the recovery
folder".

## What the app does now

| Situation | Before | Now |
|---|---|---|
| Saving fails (also "Save as") | Capture only in memory | A copy is in the recovery folder. The task still shows the failure; retry still works |
| Save skipped (existing file), then upload or another risky step | Step refused, nothing saved | A recovery copy is written, then the step runs |
| Save skipped, nothing risky follows | Nothing saved | Unchanged (you declined the save) |

**You may notice:** after "skip + upload", the copy stays in the recovery folder, as it already does for an upload with
saving turned off (a recovery copy is deleted only when a second file exists).

Code: `features/domain/tasks/src/` (`pipeline/image_steps.rs`, `queue.rs`, `registry.rs`, `commands.rs`).

## Evidence

| Task | Criterion | Method | Result | Verdict |
|---|---|---|---|---|
| L1 | Failed save and failed "Save as" leave a copy; a failing retry writes no second one | `image.rs`: `a_failed_save_keeps_a_recovery_copy`, `a_failed_save_as_keeps_a_recovery_copy` | Failed before the fix, pass after | PASS |
| L2 | Skipped save still uploads, with a copy on disk, old file untouched | `upload.rs`: `a_skipped_save_still_uploads_after_keeping_a_recovery_copy` (Cancel and Ask) | Failed before (`tasks.persist_first`), passes after; fails again with the fix switched off | PASS |
| Edge | Skip with nothing risky writes nothing | `image.rs`: `a_skipped_save_with_nothing_risky_after_it_leaves_no_recovery_copy` | pass | PASS |
| All | Feature tests | `cargo test -p sx-feature-tasks` | 297 passed, 0 failed | PASS |
| All | Lint, format, comments, layers, boundaries, UI rule | `cargo clippy … -D warnings`, `cargo fmt --check`, `cargo xtask …` | clean | PASS |
| All | Whole workspace | `cargo test --workspace --no-fail-fast` | 5,836 passed, 2 failed, 11 ignored | see below |
| All | E2E, all suites | `cargo xtask e2e` | 148 suites: 1,021 passed, 9 failed, 16 ignored | see below |
| All | E2E, the suites with 8 of those failures, after creating `/run/sshd` | `cargo xtask e2e --suite destinations --suite remote_storage_window --suite layout_parity --suite pin_to_screen_cases` | 189 results, 0 failed | PASS |

## What still fails (not caused by this fix)

| Case | Why it is not this fix |
|---|---|
| `xtask` `a_path_that_cannot_be_deleted…` | Tests run as root here (same before) |
| `wiring_thumbnail` `a_default_click_on_a_file_that_is_not_a_picture…` | **Unstable:** failed 1 of 20 runs both with and without the fix |
| E2E `ui_lifecycle::open_then_close_ends_in_down_after_the_linger` | Same failure before the fix, here and on GitHub |
| E2E `pin_to_screen_cases` (failed once in the full run) | Passed in the rerun; it also failed on GitHub before the fix |

The SFTP cases, BLOCKED in [03-linux-health.md](03-linux-health.md), now ran and passed. They needed `USER` set and
`/run/sshd` to exist.

## Not verified

- `cargo xtask ci` as one command (`deny`, `orig-check`, `trace` not run; `trace` needs commit `6f1119d1`).
- On a real desktop. To check L1: make the screenshots folder read-only, capture, then look in `<ShareX folder>/Recovery`.
- Windows and macOS (on hold; the changed code is shared by all three).

## Seen while fixing, not changed

With "file exists" set to Ask, **closing** that window stops the task and writes no file (read in code). It is a choice
of the user, but the capture is gone after quit.
