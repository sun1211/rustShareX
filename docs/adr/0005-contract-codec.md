# 0005 · Contract codec: typed serde structs, `extra` map, `KnownOrRaw<T>`, original key names

- **Status:** Proposed
- **Date:** 2026-11-26
- **Card:** R0-02
- **Deciders:** owner (+ copilot-cli)

## Context

Settings, workflows, history and backups are the original ShareX Contract files (T3). Import and export with the
original must be lossless, including keys this app does not know (decision D10; `$TS` ADR 0012; architect §13).

## Options

| Option | Pros | Cons |
|---|---|---|
| A. Typed serde structs with `#[serde(flatten)] extra` and `KnownOrRaw<T>` for enums, original key names | Lossless round-trip; typed access | More boilerplate per struct |
| B. `serde_json::Value` everywhere | Trivial | No typing, errors found late |
| C. Own key names | Cleaner | Breaks import/export |

## Decision

A. Every Contract struct keeps the original key names, stores unknown keys in `extra`, and wraps enums whose
original values may be unknown in `KnownOrRaw<T>`. JSON `null` is converted to `Option` at the codec boundary
(`libs/sharex-json`, R2-01). Contracts crate holds types only (convention §5.1).

## Consequences

Round-trip tests (read → write → read equal, unknown keys kept) are the gate of R2. Adding a key is additive; renaming
is a breaking Contract change that needs an ADR.
