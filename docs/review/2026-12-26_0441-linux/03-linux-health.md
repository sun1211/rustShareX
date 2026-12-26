# T3 · Is the Linux app working?

Commit tested: `e05ab748`. Date: 2026-12-26 (UTC). Ubuntu 24.04, virtual X11 screen (no real graphics card, no Wayland).

## Verdict

**No app code was changed by this review, so it cannot have broken anything.** The current Linux app passes its checks,
except the points below. **E2E is not fully green: 1 case fails repeatably (here and on GitHub), 1 more fails on GitHub only.**

## Results

| Check | Command | Result |
|---|---|---|
| Release build | `cargo build --release -p sharex-desktop` | ok, 49,179,872 bytes |
| Format | `cargo fmt --all -- --check` | exit 0 |
| Lint | `cargo clippy --workspace --all-targets -- -D warnings` | exit 0 |
| Structure checks | see [01-structure.md](01-structure.md) | all ok |
| Unit and integration tests | `cargo test --workspace --no-fail-fast` | 5,831 passed, 3 failed, 11 ignored |
| E2E, first run | `cargo xtask e2e` | 147 suites: 1,022 passed, 8 failed, 16 ignored |
| E2E, rerun of the 4 failing suites | `cargo xtask e2e --suite destinations --suite layout_parity --suite remote_storage_window --suite ui_lifecycle` | the same 8 failed |

Tests and E2E ran inside `xvfb-run … dbus-run-session -- scripts/ci/linux-session.sh`, as the project's CI does.

## The 3 unit-test failures: caused by this test machine

Each passed when run alone with the condition removed.

| Test | Cause here | Proof |
|---|---|---|
| `kill_tree_stops_grandchildren` | The container does not collect ended processes | Passed under a parent that does (`PR_SET_CHILD_SUBREAPER`) |
| `a_creation_the_os_delivers_twice_is_reported_once` | `fs.inotify.max_user_instances` = 128: `Too many open files` | Passed with 1024 |
| `a_path_that_cannot_be_deleted_is_reported_and_the_others_still_go` | Tests ran as root, which can delete everything | Passed as an unprivileged user |

Note: 128 is the limit this machine had before the run. On a desktop with the same limit, the watcher test may fail too.
How many such watches the app itself needs was not measured.

## The 8 E2E failures

| Cases | Status | Reason |
|---|---|---|
| 7 SFTP cases (`destinations` 3, `layout_parity` 2, `remote_storage_window` 2) | **BLOCKED** (2 attempts) | Run 1: `OpenSSH sshd is not installed`. Run 2, after installing it: `neither USER nor LOGNAME names the current user` |
| `ui_lifecycle::open_then_close_ends_in_down_after_the_linger` | **FAIL** (failed in both runs) | `after the close the states were ["linger", "down"], wanted up, linger, down`. Whether this is a test timing fault or an app fault was not established |

To run the SFTP cases (they were **not verified**; SFTP on Linux is unproven by this review):

```bash
USER=$(id -un) xvfb-run -a -s "-screen 0 1920x1200x24 -noreset" dbus-run-session -- ./scripts/ci/linux-session.sh cargo xtask e2e --suite destinations --suite layout_parity --suite remote_storage_window
```

## GitHub CI, same commit (`e05ab748`), Ubuntu runners

Read with `gh api …/actions/runs/<id>/jobs` and the e2e job log.

| Job | Result |
|---|---|
| `ci (ubuntu-24.04)` | success |
| `native (ubuntu-22.04)` | success |
| `os-backends / linux` | success |
| `e2e (ubuntu-24.04)` | **failure**: 2 of 1,046 results' suites failed: `ui_lifecycle`, `pin_to_screen_cases` |

- The 7 SFTP cases that are BLOCKED here **passed there** (`... ok` in the job log).
- `ui_lifecycle::open_then_close_ends_in_down_after_the_linger` fails there with the same message, so it is **reproducible**.
- `pintoscreenfromscreen_pins_the_dragged_region_over_its_place_on_the_screen` failed there (picture 270x160, window
  294x184) and passed here, so it is **not stable**.

Windows and macOS jobs also failed; they are on hold and were not examined.

## Not verified

- `cargo xtask ci` as one command (its parts were run separately; `deny`, `orig-check` and `trace` were not run).
- Wayland, a real desktop (GNOME, KDE), a real graphics card, real hotkeys and real upload services.

Per-case E2E results: `apps/desktop/tests/e2e/E2E-REPORT.md` (Linux column updated by these runs).
