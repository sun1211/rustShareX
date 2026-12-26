# Windows: build, checks and tests

Machine: Windows 11 Enterprise 10.0.26200, i7-12700H (20 logical CPUs), 32 GB RAM, one display 2560×1600 at 150 %, Rust 1.100.0
MSVC, FFmpeg 8.1.2. Date: 2026-12-26.

## Checks

| Command | Result |
|---|---|
| `cargo clippy --workspace --all-targets -- -D warnings` | pass (21 min from an empty `target/`) |
| `cargo clippy -p sharex-desktop --all-targets --features e2e -- -D warnings` | **failed** to compile (4 causes), now pass |
| `cargo fmt --all -- --check` | **fails**: `os error 206` (command line too long). `cargo xtask ci` now checks per package and passes this step |
| `cargo xtask ci --no-e2e` | format and clippy pass, then stops: `commit 6f1119d1 is not in this clone` |
| `layers`, `boundaries`, `contracts`, `duplicates`, `comments`, `ui-rule`, `resource-rules`, `i18n`, `deny`, `status --check`, `fixtures --check`, `fixtures --check-oracle`, `gen-config --check`, `gen-theme --check` | pass |
| `cargo xtask settings-readers` | **fails**, also on the base commit: `themeOptions.useSystemAccentColor has a reader now; remove the entry` |

## `cargo test --workspace --no-fail-fast`

**5,712 passed, 66 failed, 11 ignored** (734 test programs), run at commit `92a9c236`. One of the 66 was fixed afterwards
(`b1361e42`), and its suite's 4 `action` cases pass. No other case was re-run.

No failure was found to be a product bug. How sure that is differs per group:

| Group | Count | Cause | How sure |
|---|---|---|---|
| Path separator | 44 | Expected `/shots/shot.png`, got `/shots\shot.png`. `Path::join` is correct on Windows | Sure: the two sides differ only in separators |
| Fake files looked up by exact text | 8 | Same cause, seen indirectly: 3 FFmpeg `ensure`/download, 2 task-menu actions, history import, thumbnail, watch folder | Likely, not proven case by case |
| Recording review | 2 | Test asks `ends_with("/ScreenRecording-1.mp4")` | Sure for the text; nothing else was checked |
| Studio undo | 1 | Test joins `takes/one.mkv`, the library lists `takes\one.mkv` | Likely |
| Preview thread | 1 | `thread_names()` returns nothing on Windows by design (`native/memory/threads.rs:18`) | Sure |
| Pixel goldens | 8 | annotations 2, beautify 1, effects 3, studio captions 1, resize 1: pixels differ from the saved pictures | Cause **not** investigated |
| `resource_size` | 1 | Calls `size -m`, a macOS tool | Sure |
| CLI action | 1 | Test passed `powershell.exe` without a path; an action's program must exist as a file | Sure, fixed |

**Not changed on purpose:** the expected values of the 65 still failing. Project rule: never change a test to make it pass.
Making them platform independent needs the owner's approval; the pixel goldens also need someone to look at the differences.

## Second run, after the fixes (commit `483671de`)

**5,717 passed, 66 failed, 11 ignored.** Same failures as above except: the CLI `action` case now passes, and
`a_default_click_on_a_file_that_is_not_a_picture_opens_it_with_the_system` failed once. That case passed in the first run and
15 of 15 times alone, so it is flaky under load; cause not found. Commits after `483671de` touch `xtask` and documents only
(`xtask` unit tests: 113 passed).

## What this means for "runs cross platform"

Only the Windows target is installed here. macOS and Linux were **not compiled or tested**. The product changes are behind
`cfg(windows)` or keep the old behaviour there. One tooling change also runs on macOS and Linux: `cargo xtask e2e` now stops
leftover apps when a suite exits, before reading the rest of its output. To verify on those systems: `cargo xtask ci`.
