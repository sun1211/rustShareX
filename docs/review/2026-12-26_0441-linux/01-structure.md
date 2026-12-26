# T1 · Current structure (Linux)

Commit reviewed: `e05ab748`. Date: 2026-12-26 (UTC).

## Verdict

**The structure is sound. The problems are in the documents, not in the code layout.**

## How the app is laid out

One process. The code is 85 Rust packages in layers; a lower layer never uses a higher one:

`libs/` (pure logic) → `crates/` (kernel, OS access, UI shell) → `features/` (capture, upload, …) → `apps/` (the program)

| Part | Packages |
|---|---|
| `libs` | 35 |
| `features` (28 domain, 7 core, 1 catalog) | 36 |
| `crates` | 10 |
| `apps` | 3 |
| `xtask` (build and check tool) | 1 |

Size: 671,220 lines in all tracked `.rs` files (`git ls-files '*.rs' | xargs cat | wc -l`), tests included.

## What is good (checked)

The project's own structure checks all passed:

| `cargo xtask …` | Output |
|---|---|
| `layers` | `ok (85 scanned)` |
| `boundaries` | `ok (85 scanned)` |
| `contracts` | `ok (33 scanned)` |
| `duplicates` | `ok (1 scanned)` |
| `comments` | `ok (2358 files, 0 baseline exceptions)` |
| `ui-rule` | `ok (317 files)` |
| `settings-readers` | `ok (261 paths, 1527 files, 6 allowed)` |
| `resource-rules` | `ok (2312 files; …)` |
| `i18n` | `ok (2 crate(s), 56 key(s))` |
| `status --check` | `up to date` |

Why this matters: `layers` and `boundaries` are the checks that fail when a lower layer uses a higher one, or when code
reaches the OS around `crates/platform`. Linux OS code is in `crates/platform/src/native/linux/` (shared desktop parts in
`native/desktop/`).

## What should be fixed

| # | Severity | Problem and evidence | Why it is a problem | What to do |
|---|---|---|---|---|
| S1 | Medium | `README.md:184`: `git clone -b rust_migrate https://github.com/sun1211/shareX_new.git`. `git remote -v` shows `github.com/sun1211/rustShareX` | A new user builds another source. Whether `shareX_new` exists was not checked | Point the command at this repository |
| S2 | Medium | `CLAUDE.md:38` and `AGENTS.md:38`: "Until R0-01 lands there is no Cargo workspace; this branch is docs only." `docs/architect.md:20`: "No Rust code exists yet." | There are 85 packages. AI agents and new people act on these lines | Delete or update them |
| S3 | Low | `docs/development.md:75`: "Visual baselines exist for macOS only". `visual/linux/` holds 21 images | Linux visual tests may be skipped by mistake | Update the line |
| S4 | Low | `docs/architect.md:20` links `plan/README.md`; `ls docs/plan/README.md` → `No such file or directory` | Broken link | Fix the link |
| S5 | Medium | `git cat-file -t 6f1119d1` → `fatal: Not a valid object name` (this clone is shallow) | `$TS`, the named reference for behavior, cannot be read here, so parity with it was **not checked** | Keep a tag or branch of that commit on GitHub, or deepen the clone |
| S6 | Low | Very large functions, for example `apps/desktop/src/lib.rs:518 show` (about 518 lines) and `apps/desktop/src/compose.rs:212 compose_in` (about 319 lines). Lengths are a brace-matching estimate | Startup wiring is the easiest place to break the app | Split only when other work touches them |
| S7 | Low | `Cargo.toml`: `exclude = ["vendor"]` (a copy of eframe's frame loop, not linted or tested as a member) | Upstream fixes do not arrive by themselves | Compare with upstream on each egui upgrade |

## Not checked

- `cargo xtask trace` and `orig-check` (need `6f1119d1`).
- Windows and macOS code (on hold, as requested).
