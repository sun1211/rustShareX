# Documentation

ShareX rebuilt as a native Rust desktop application (branch `rust_migrate`). The TypeScript/Electron app it replaces
(`$TS`) is on `main` @ `6f1119d1`; the original ShareX 21 (`$ORIG`) is at
`6f1119d1:docs/reseach/shareX_old/` (removed from this branch; read it with `git show 6f1119d1:docs/reseach/shareX_old/<path>`).

## Start here

| Document | For |
|---|---|
| [`plan/00-migration-report.md`](plan/00-migration-report.md) | **The review report**: analysis, strategy, risks, effort, owner decisions |
| [`architect.md`](architect.md) | System design: kernel, features, platform, UI, flows, invariants |
| [`convention.md`](convention.md) | Code rules (boundaries, OS access, Rust style, UI rule, comments, errors, logging, tests, commits) |
| [`development.md`](development.md) | Setup, commands, run options, tests and layout for people who change the code |
| [`testing.md`](testing.md) | Test levels, fakes, fixtures, control channel, coverage contract |
| [`plan/README.md`](plan/README.md) | Decisions, phases R0–R9, gates, lanes, card format |
| [`plan/migrations_rust/STATUS.md`](plan/migrations_rust/STATUS.md) | Status board of the 152 cards |
| [`plan/AGENT_PROTOCOL.md`](plan/AGENT_PROTOCOL.md) | How to pick up and finish a card |
| [`plan/migrations_rust/module-map.md`](plan/migrations_rust/module-map.md) | Every `$TS` module → its Rust home |
| [`plan/test-migration.md`](plan/test-migration.md) | How the `$TS` unit and E2E tests are ported |
| [`adr/`](adr/README.md) | Architecture decisions |
| [`dependencies.md`](dependencies.md) | Dependency register: purpose, licence, allowed users, build story |

## What the app must do (behaviour references, unchanged from `$TS`)

| Document | Contents |
|---|---|
| [`review/sharex-functionality-inventory.md`](review/sharex-functionality-inventory.md) | 410 functions (F-IDs) |
| [`flow/`](flow/README.md) | 19 flows of the original, 205 test scenarios (FS-IDs), deviations X1–X16 |
| [`design/`](design/README.md) | 115 screens (S-IDs) with their control checklists, catalog, design system, visual design v2 |
| [`review/sharex-settings-reference.md`](review/sharex-settings-reference.md) | Every settings key: default, secret, kind, platform |
| [`reseach/`](reseach/sharex-cross-platform-migration-research.md) | Research on the original, the destinations audit, spike reports, `$ORIG` |

Their "Build card" / "owner" columns name `$TS` cards (`P3-12`); the Rust card that owns each `$TS` card is in its
**Ports** line ([`plan/README.md`](plan/README.md) §5).

## Written later by cards

`control-protocol.md` (R5-07), `testing-matrix.md` (generated, R0-05), `cli.md` (R9-10),
`release-verification.md` and `user-guide.md` (R9-17), `reseach/spikes-rust/` (R0-10..R0-17).
