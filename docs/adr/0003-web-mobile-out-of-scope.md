# 0003 · Web and mobile are out of scope; libraries stay portable

- **Status:** Proposed
- **Date:** 2026-11-26
- **Card:** R0-02
- **Deciders:** owner (+ copilot-cli)

## Context

`$TS` had web and mobile phases (8–9). The Rust plan targets the desktop app, `sharex-cli` and
`sharex-native-host` (plan RD1).

## Options

| Option | Pros | Cons |
|---|---|---|
| A. Desktop + CLI + native host only; libraries free of OS/UI code | Focus; parity first | Web/mobile later need a new plan |
| B. Include web/mobile now | Wider reach | Triples scope |

## Decision

A. No web or mobile crates. Libraries (`libs/*`) contain no OS or UI code (convention §5.1) so a WASM or mobile
target can reuse them later. The `$TS` cards that are dropped are listed in `docs/plan/module-map.md` §4.

## Consequences

`$TS` web/mobile cards are not ported. Re-opening this needs a new ADR and plan.
