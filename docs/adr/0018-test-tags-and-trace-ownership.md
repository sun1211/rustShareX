# 0018 · Test tags and trace ownership

- **Status:** Proposed
- **Date:** 2026-11-26
- **Card:** R0-05
- **Deciders:** owner (+ copilot-cli)

## Context

Every F, FS and S id of the inventories must be provably tested (testing.md §6). Ids were owned by `$TS` cards; the
Rust plan has its own cards (plan README §5, RD9).

## Options

| Option | Pros | Cons |
|---|---|---|
| A. `/// Covers: [ID]` doc tag above each test; ownership through each Rust card's **Ports** line | Same ids as `$TS`; greppable; no registry file | Ids in the docs must stay parseable |
| B. A central coverage table | Easy to read | Drifts from the tests |
| C. Annotate with proc macros | Typed | Extra crate, compile cost |

## Decision

A. `cargo xtask trace` reads ids from the inventory (ranges such as `F-PIPE-04..25` are expanded), the flow tables
and the design index; tags from every `*.rs` outside `xtask/`; a file under `apps/desktop/tests/e2e/` is E2E,
under `…/e2e/visual/` or named `visual_*.rs` visual, anything else unit. An id is enforced once every Rust card that
owns it is `done` (`--card <id>` treats that card as done). Range tags earn nothing and fail the run. Exemptions live
in `xtask/trace-exemptions.toml` with a reason and an approver; the D11 ids are built in.

## Consequences

The F-id count is 468 after expanding the four range rows of the inventory (412 rows); the plan text says 410.
The ADR keeps the stricter reading (inventory header: "ranges count each named item").
