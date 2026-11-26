# 0002 · Native Rust single-process architecture and the ShareX deviations T1–T8

- **Status:** Proposed
- **Date:** 2026-11-26
- **Card:** R0-02
- **Deciders:** owner (+ copilot-cli)

## Context

`docs/architect.md` defines a single-process native application: contracts ← platform/libs ← kernel ← features ←
UI ← apps, one dispatcher pipeline, effects after commit, a single writer on the UI thread. ShareX differs from the
template it descends from in eight points (architect §19.2).

## Options

| Option | Pros | Cons |
|---|---|---|
| A. The architecture of `docs/architect.md` with deviations T1–T8 | Same behaviour as `$TS` (oracle), testable without a window, no helper processes (RD5) | More ceremony than a direct port |
| B. Keep Electron and move logic to Rust through napi | Smaller rewrite | Mixed runtime, browser kept (rejected by RD7) |

## Decision

A. Deviations accepted as stated in architect §19.2: T1 extra origins (`Hotkey`, `Launch`, `NativeMessage`,
`Watch`, `Timer`); T2 documents are editor sessions, tasks are app-slice rows; T3 settings persist as the original
Contract files; T4 interactive pipeline steps are task states (`AwaitingUser`) answered by `tasks.answer`; T5 kernel
inbox and scheduler; T6 kernel blob table; T7 extra binaries `sharex-cli` and `sharex-native-host`, FFmpeg as a
child process; T8 overlay viewports pre-created and hidden. SD6 / RD5: `objc2` and `windows` crates replace the
Swift and PowerShell/C# helpers.

## Consequences

`cargo xtask layers` and `boundaries` (R0-03) enforce the dependency direction. A change to these deviations needs a
new ADR superseding this one.
