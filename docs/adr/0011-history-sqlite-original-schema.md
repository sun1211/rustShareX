# 0011 · History in SQLite with the original schema, behind `HistoryDb`

- **Status:** Proposed
- **Date:** 2026-11-27
- **Card:** R4-09
- **Deciders:** owner (+ copilot-cli)

## Context

The upload history must stay readable by the original ShareX (`History.db`, table `History`) and importable from
`History.json` / `History.xml` (parity first, plan D18). `$TS` kept it behind a store interface. The feature must not
touch SQLite or the file system directly (convention §11).

## Options

| Option | Pros | Cons |
|---|---|---|
| A. Feature depends only on the platform `HistoryDb` trait; the native SQLite implementation is a platform card | Pure feature, tested on the memory fake; the file stays compatible with the original | Native implementation is not verified by this card |
| B. `rusqlite` inside the feature | One crate | Breaks the layer rule, no fake for tests |
| C. A new JSON file format | Simple | Loses compatibility with the original database |

## Decision

A. The `history` feature (`features/domain/history`) uses `HistoryDb`, `FileSystem` and `HttpClient` only. The original
schema (`libs/history-format` `HISTORY_TABLE_SQL`) is the contract of the native implementation. Legacy files are
imported once and moved to the backup folder. Jobs and effects do not receive the platform bundle yet, so the
feature captures the `Arc` handles when it is built (`History::new(&Platform)`) and commands reach them through a
never-written slice; the kernel stays unchanged until its job environment carries the platform (architect §7.0).

## Consequences

- Tests run on `TestKernel` with the in-memory database; the native implementation needs its own contract test.
- When the kernel adds the platform to `JobEnv`/`EffectEnv`, the `HistoryEnv` slice can be removed without changing any
  command id or JSON shape.
- Sandbox mode (no personal folder) builds the feature with no database; every command but `history.record` is disabled.
