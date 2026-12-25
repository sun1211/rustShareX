# ShareX (Rust)

Native Rust rewrite of ShareX: screen capture, recording, image editor, tools and uploads, with an `egui` UI
(`egui` + `wgpu`, own frame loop). Branch `rust_migrate`. macOS arm64 is the platform verified end to end; Windows and Linux are in
the CI matrix but not yet verified.

It replaces the TypeScript/Electron port on `main` (`$TS`, pinned at `6f1119d1`), which is read-only reference.
License: GPL-3.0-only.

## Resource use

Release build on macOS (Apple M1, two displays), measured 2026-12-25 with `cargo xtask resource --report` while the machine was busy
with other work.

| What | Measured |
|---|---|
| Memory in the tray, no window opened | 25 MB |
| Memory with the main window open | 46 MB |
| CPU and wake-ups while idle in the tray | 0 % and 0 per second (60 s window) |
| Threads while idle | 9 |
| Start to tray ready | 223 ms (above the limit of 200 ms) |
| Start to main window | 255 ms |
| Reopen the app to its main window | 57 ms |
| CPU time in the first 5 s | 0.19 s |
| App binary | 45.3 MB (gzip 22.9 MB, xz 15.6 MB); above the limit of 38 MB |
| Hotkey to capture overlay | 90 ms (median of 10, 2026-12-24, earlier build) |
| Memory in the tray after a window was used | about 41 MB (one reading, earlier build) |

Speed values are medians of 5 starts, idle values one run. The window, GPU and UI are built only when a window is wanted and released 60 s after
the last one closes ([ADR 0024](docs/adr/0024-ui-stack-on-demand.md)).

**Measure it yourself** (macOS; quit ShareX first):

```sh
cargo xtask resource --report          # builds the release app, measures about 7 minutes, prints the table
cargo xtask resource --report --full   # the runs and 5 minute windows of the limits, about 45 minutes
```

The report is `target/resource-report/report.md` (or below `CARGO_TARGET_DIR`): what was measured, the limit, the goal and the result. FAIL does not stop the
command. It types no keys, so the hotkey, memory after heavy use and long sessions stay "not measured". Nothing was measured on Windows or Linux.
More: [`docs/plan/v8/PERF_RESOURCE_METHODS_v8.md`](docs/plan/v8/PERF_RESOURCE_METHODS_v8.md).

## Requirements

- [rustup](https://rustup.rs). `rust-toolchain.toml` pins Rust `1.100.0` (+ rustfmt, clippy, llvm-tools) and rustup
  installs it on the first `cargo` call.
- `git` with the history of `main` (`git fetch origin main`): `orig-check` and `trace` read the pinned `$TS` commit.
- macOS, for captions from speech: `cmake` (`brew install cmake`).
- For `cargo xtask ci`: `cargo-deny`. For CI parity: `cargo-nextest`, `cargo-llvm-cov`. For fuzzing: `cargo-fuzz` + nightly.
- Linux, for e2e: `xvfb dbus-x11 libxkbcommon-dev libgtk-3-dev`.

```sh
git config core.hooksPath .githooks   # once per clone: pre-commit runs `cargo xtask comments --staged`
cargo build                           # whole workspace
```

## Commands

`cargo xtask <command>` is the repo's task runner (alias in `.cargo/config.toml`), like `npm run <script>`.

| Goal | Command |
|---|---|
| **Run the desktop app** | `cargo run -p sharex-desktop` |
| Run without touching your real data | `cargo run -p sharex-desktop -- -sandbox -NoHotkeys` |
| Run the command-line tool | `cargo run -p sharex-cli -- --help` (`commands`, `inspect`, `config path`; all take `--json`) |
| Release build | `cargo build --release -p sharex-desktop` |
| **Resource use**: build, measure, report | `cargo xtask resource --report` (`--full`: longer; `--bin <path>`: skips the build), see [Resource use](#resource-use) |
| Speech program of the Studio (macOS) | `cargo xtask whisper` after the release build: builds whisper.cpp from its pinned source and puts `whisper-cli` beside the app. Needs `cmake` |
| **All tests** (unit, feature, contract; fakes) | `cargo test --workspace` (or `cargo nextest run --workspace`) |
| One crate | `cargo test -p sx-cli-args` |
| Desktop e2e, every suite | `cargo xtask e2e` |
| One e2e suite / visual only | `cargo xtask e2e --suite smoke` / `cargo xtask e2e --visual` |
| **Everything CI runs** | `cargo xtask ci` (slow: includes e2e) |
| Format / lint | `cargo fmt --all` / `cargo clippy --workspace --all-targets -- -D warnings` |
| Step-comment check (convention §7.1) | `cargo xtask comments` |
| Layering, boundaries, UI rule, i18n | `cargo xtask layers`, `boundaries`, `ui-rule`, `i18n` |
| Traceability of tests to ids | `cargo xtask trace` · `--card <id>` · `--enforce` · `--check-ports` |
| Card status board up to date | `cargo xtask status --check` |
| Generated code up to date | `cargo xtask gen-config --check`, `cargo xtask gen-theme --check` |
| Fixtures | `cargo xtask fixtures --check` (also `--check-oracle`, `gen-display-layouts`, `build-fake-ffmpeg`) |
| Performance budgets | `cargo xtask budget` (runs the benches; `--update` rewrites the baseline; `--no-run` re-judges the last run and needs `target/criterion`) |
| Fuzz (nightly) | `cd fuzz && cargo fuzz list`, then `cargo fuzz run <target>` |
| Remove generated files (build output, e2e output, `.DS_Store`, …) of the checkout **and of each agent worktree**, plus the test leftovers in the system temp folder (`sharex-*`, `sx-*`, `xtask-*`, `sxcu-*`, `parity-*`; yours, unchanged for an hour); always keeps `target/parity` and the worktrees' own work | `cargo xtask clean --dry-run` to list, then `cargo xtask clean` (asks first; `--yes` skips, `--keep-assets` keeps slow downloads) |
| Remove only `target/` | `cargo clean` (built in; an alias cannot replace it) |

Package names: `sharex-desktop`, `sharex-cli`, `sharex-native-host`, `xtask`; every library, crate and feature is
`sx-<dir>` or `sx-feature-<dir>` (`libs/cli-args` → `sx-cli-args`, `features/domain/capture` → `sx-feature-capture`).

## Run options

Startup flags (desktop): `-silent`, `-multi`, `-portable`, `-sandbox`, `-NoHotkeys`, `-AutoClose`.

| Variable | Effect |
|---|---|
| `SHAREX_PERSONAL_FOLDER` | Personal folder (default `~/Documents/ShareX`; `-portable` uses `<exe dir>/ShareX`) |
| `SHAREX_PERF=1` | Print performance marks |
| `UPDATE_BASELINES=1` / `all` | Visual e2e: write missing baselines / re-record all (owner review required) |

The `SHAREX_E2E_*` and `SHAREX_CONTROL_*` variables exist only in a `--features e2e` build; a normal build never links
the control channel. They are listed in [`docs/testing.md`](docs/testing.md) §4.

## Testing

| Level | Where | Runs with |
|---|---|---|
| Unit and feature | `src/` and `tests/` of each crate | `cargo test --workspace` |
| Contract (fakes vs. real OS) | `crates/platform` | fakes by default; real OS: `cargo test -p sx-platform --features native-tests -- --ignored` |
| Desktop e2e and visual | `apps/desktop/tests/e2e/` (the real app, driven over the control channel) | `cargo xtask e2e` |
| Fuzz and benchmarks | `fuzz/`, `xtask/budgets/` | `cargo fuzz run`, `cargo xtask budget` |

- `cargo xtask e2e` rewrites the result columns of `apps/desktop/tests/e2e/E2E-REPORT.md`; commit that file when you
  add, change or re-run a case. To run a suite without touching it:
  `cargo test --profile e2e -p sharex-desktop --features e2e --test <suite> -- --test-threads=1`.
- On Linux wrap e2e in a virtual display: `xvfb-run -a cargo xtask e2e`.
- Visual baselines exist for macOS only (`apps/desktop/tests/e2e/visual/mac/`).

## Verify before you commit

1. `cargo fmt --all` and `cargo xtask comments` (the pre-commit hook runs the second one on staged files).
2. `cargo test -p <crate you changed>`, then `cargo test --workspace`.
3. If you touched a screen or flow: `cargo xtask e2e --suite <name>`.
4. If you finished a card: `cargo xtask trace --card <id>` must be green.
5. `cargo xtask ci` must pass before a card is handed off.

Commits: Conventional Commits with a `Refs: <card>` line, no `Co-Authored-By:` or AI trailer (convention §17.1).

## Layout

| Path | Contents |
|---|---|
| `apps/` | `desktop` (the app), `cli`, `native-host` (browser extension host) |
| `features/` | `core/*` and `domain/*` features (settings, capture, editor, upload, …) and the `catalog` |
| `crates/` | `contracts`, `kernel`, `platform` (the only door to the OS), `shell`, `ui-kit`, `control`, `e2e-client`, `test-support` |
| `libs/` | Pure libraries: imaging, codecs, uploaders, config, geometry, … |
| `xtask/` | The task runner and its checks |
| `fixtures/`, `fuzz/`, `spikes/` | Test data, fuzz targets, throwaway research |
| `docs/` | Design, conventions, plan |

## Read next

- [`CLAUDE.md`](CLAUDE.md): the core rules and traps (also for humans).
- [`docs/convention.md`](docs/convention.md) (rules), [`docs/architect.md`](docs/architect.md) (design),
  [`docs/testing.md`](docs/testing.md) (test levels and harness).
- [`docs/plan/completion/PLAN.md`](docs/plan/completion/PLAN.md): work queue.
  [`docs/plan/migrations_rust/STATUS.md`](docs/plan/migrations_rust/STATUS.md): card status board.
- [`docs/README.md`](docs/README.md): index of all documents.
