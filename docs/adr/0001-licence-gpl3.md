# 0001 · Licence: GPL-3.0

- **Status:** Proposed
- **Date:** 2026-11-26
- **Card:** R0-02
- **Deciders:** owner (+ copilot-cli)

## Context

ShareX (the original) is GPL-3.0. The Rust port reuses its behaviour, effects, icons, sounds and translations, and
the `$TS` port's code. `$TS` ADR 0001 already chose GPL-3.0.

## Options

| Option | Pros | Cons |
|---|---|---|
| A. GPL-3.0-only | Compatible with the original; code, icons, sounds and translations can be ported | Every dependency must be GPL-3.0 compatible |
| B. Permissive licence | Wider reuse | Cannot contain ported original code |

## Decision

A. The workspace is `GPL-3.0-only` (`[workspace.package] license`). Attribution of ported material goes in `NOTICE`.
`deny.toml` allows only GPL-3.0-compatible licences and `cargo deny check` (R0-03) enforces it.

## Consequences

New dependencies are checked against `deny.toml` and listed in `docs/dependencies.md`. Closed-source or
GPL-incompatible crates are not usable.
