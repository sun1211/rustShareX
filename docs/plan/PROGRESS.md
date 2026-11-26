# Progress

What actually exists, written as work lands. In direct mode (README §9) every session appends a section.

## Format

```md
## 2026-MM-DD · <slice> · <agent>
- **Commits:** <first>..<last>
- **Cards done:** R2-05, R2-06 (STATUS rows updated with hashes)
- **Cards partial:** R2-02 — missing: Print and Proxy sections (Notes list them)
- **Evidence:** `cargo test -p sx-name-pattern` → 41 passed; oracle 512/512; `$TS` cases 41 → 41 (per-task table in
  the handoff, convention §17.2)
- **Full run:** build ok · `cargo xtask ci` ok · tests N passed / 0 failed / M ignored · trace green
- **NOT VERIFIED:** none | <task> — owner runs `<exact command>`
- **`$TS` vs original differences found:** …
- **Deviations / decisions:** …
- **Next:** …
```

## Log

### 2026-11-22 · Branch and plan · claude-cli

- Branch `rust_migrate` created from `main` @ `6f1119d1` (`$TS` v1.1.0).
- Removed the TypeScript/Electron project from this branch (apps, packages, tools, spikes, fixtures, JS tooling, CI,
  TS docs); it stays complete on `main`. Kept: `docs/reseach/` (without `shareX_old/`: `$ORIG` is read from `6f1119d1`), `docs/flow/`, `docs/design/`,
  `docs/review/sharex-functionality-inventory.md`, `docs/review/sharex-settings-reference.md`, `LICENSE`.
- Written: `docs/architect.md`, `docs/convention.md`, `docs/testing.md`, `docs/adr/`, `docs/plan/**` (152 cards),
  `CLAUDE.md`/`AGENTS.md` for Rust.
- No code. Next: owner review of [`00-migration-report.md`](00-migration-report.md) §8 decisions, then R0-01 and R0-02.

### 2026-11-26 · R0-01 workspace scaffold · copilot-cli

- **Cards partial:** R0-01 — missing: Windows/Linux runs (macOS arm64 verified).
- **Evidence:** `cargo xtask ci` exit 0; `cargo test -p xtask` 5 passed; `orig-check` pass + 3 failure paths shown (handoffs/R0-01.md).
- **NOT VERIFIED:** Windows/Linux — owner runs `cargo build --workspace && cargo test --workspace`.
- **Next:** R0-02 (ADRs), then R0-03..R0-06 (xtask checks), R1-01 (contracts).

### 2026-11-26 · R0-02, R0-04, R0-06, R0-03 · copilot-cli

- **Cards done:** R0-03, R0-04, R0-06. **Partial:** R0-02 (ADRs Proposed, owner acceptance pending).
- **Evidence:** `cargo xtask ci` exit 0; xtask tests 25 passed / 0 failed; each checker shown failing on a violation and passing on the workspace (handoffs R0-02/03/04/06).
- **NOT VERIFIED:** `cargo deny check advisories` (network).
- **Next:** R0-05 (trace/status/port-count), R0-07 (CI), then R1.

### 2026-11-26 · R0-05 trace checker · copilot-cli

- **Cards done:** R0-05 (`trace`, `status`, `port-count`, ADR 0018 Proposed, `docs/testing-matrix.md`).
- **Evidence:** `cargo xtask ci` exit 0; xtask tests 41 passed; `trace --check-ports` 217 `$TS` cards mapped or dropped.
- **Note:** F-id count 468 (ranges expanded) vs 410 in the plan text.
- **Next:** R0-07 (CI workflows), R0-08/09 (fixtures, oracle), then R1.

### 2026-11-26 · R0-07 CI workflows · copilot-cli

- **Cards partial:** R0-07 (workflows parse; `cargo xtask ci`, nextest 41 passed, `deny advisories` ok locally; GitHub runs NOT VERIFIED).
- **Next:** R0-08/R0-09 fixtures and oracle, then R1.

## R0-08 fixtures (partial)
Copied `$TS` fixtures, wrote manifests, `xtask fixtures` (check, gen, fetch, fake-ffmpeg). Gaps: originals, ts-install. See handoffs/R0-08.md.

## R0-09 oracle corpus (partial)
Exporters on `oracle/export` (0e6b80d1): 2112 naming, 336 ffmpeg argv, 914 effect goldens; reproducible. See handoffs/R0-09.md.

## R1-12 Error and message conventions (done)
contracts: 10 unit tests + 1 doctest green (all 18 TS redact cases, describe table, http mapping).

## R1-02 libs/geometry: coordinate spaces and conversions (done)
geometry: 10 tests green (7 ported, 1 rounding parity, 2 proptests).

## R1-01 Contracts: ids, origins, OS, capabilities, job catalog, flags, events, shared slices (done)
contracts: 19 unit tests green; xtask contracts ok (31 scanned); ci exit 0.

## R1-03 Kernel A: Command, registry, Feature, KernelBuilder (done)
R1-03 kernel A: commands, registry, features, builder; 13 tests.

## R1-04 Kernel B: store, slices, transactions, read view, documents, blobs (done)
R1-04 kernel B: store, documents, blobs; 9 tests plus a mutation check.

## R1-05 Kernel C: dispatcher pipeline, policy, queue, panic guard (done)
R1-05 dispatcher: 15-step pipeline, policy, queue, panic guard; 15 tests plus a mutation check.

## R1-06 Effects, jobs, inbox, scheduler (done)
R1-06 done: 15 tests, mutation check on accept failed 4 tests then restored.

## R1-06 Effects, jobs, inbox, scheduler (done)
R1-06 done: 15 tests, mutation check on accept failed 4 tests then restored.

## R1-07 Event bus, undo, contributions (done)
R1-07 done: 16 tests, mutation (redo not cleared) caught.

## R1-08 i18n, persist, observe (done)
R1-08 done: 18 tests, mutation (path allow-listed) caught, xtask i18n negative test caught 5 problems.

## R1-08 i18n, persist, observe (done)
R1-08 done: 18 tests, mutation (path allow-listed) caught, xtask i18n negative test caught 5 problems.

## R1-10 Platform traits A + fakes + contract suites: files, system, shell (partial)
R1-10 partial: 17 platform tests + FsWriter test pass; mutation (single-instance lock ignored) caught.

## R1-10 Platform traits A + fakes + contract suites: files, system, shell (partial)
R1-10 partial: 17 platform tests + FsWriter test pass; mutation (single-instance lock ignored) caught.

## R1-10 Platform traits A + fakes + contract suites: files, system, shell (partial)
R1-10 partial: 17 platform tests + FsWriter test pass; mutation (single-instance lock ignored) caught.

## R1-11, R2-01, R2-05, R2-08, R2-10, R2-11, R2-16
R1-11 partial (28 platform tests; hotkey fake bug found and fixed). R2-01 done (36+2 tests, 288 fixtures). R2-05 partial (oracle 2112/2112). R2-10/R2-11 done (oracle 336/336). R2-08, R2-16 partial. `cargo xtask ci` green, 457 tests.
