# RS5 · control channel, AccessKit inspection, input injection, screenshots (card R0-14)

- **Card:** R0-14 · **Date:** 2026-11-27 · **Machine:** Apple-silicon arm64, macOS 27.2.1, Rust 1.100.0, eframe 0.37;
  real logged-in console (real windows, not headless).
- **Code:** `spikes/rs5-control/` (own workspace): `rs5_app` (two viewports, TCP server) and `rs5_client` (scenario).
- **Run:** `cd spikes/rs5-control && cargo build --release`, start `rs5_app`, then `rs5_client` (restart the app
  before each client run: counters persist and a re-run gives false FAILs).

## Design

Newline-delimited JSON over loopback TCP (port 47631): `{id, method, params}`. An egui `Plugin` bridges: `input_hook`
injects events per viewport, `output_hook` keeps the AccessKit node list per viewport. Methods: `ping`, `state.get`,
`ui.inspect`, `ui.clickId`, `ui.typeText`, `ui.settle`, `ui.screenshot`.

## Results (client run: failures 0)

| Check | Result |
|---|---|
| Inspect both viewports via AccessKit | PASS (nodes with ids/roles/labels) |
| 20 injected clicks by node id | PASS (counter 0 to 20) |
| Click in second viewport | PASS |
| Type "hello ShareX" | PASS (text injected in a pass after focus) |
| Idle settle | PASS (about 12 ms) |
| Screenshots of both viewports (480x240, 320x160) | PASS (content verified visually) |
| Unknown node / unknown method / garbage JSON | PASS: error replies, channel keeps working |

| Latency | median | p95 |
|---|---|---|
| `ping` | 0.14 ms | 0.26 ms |
| `ui.inspect` | 0.5 ms | 0.5-0.9 ms |
| `ui.clickId` (includes settle) | 50.4 ms (input seen in the first pass in 1.3 ms) | 55 ms |
| `ui.screenshot` (egui path) | 66.6 ms | 66.9 ms |

## Decision

Go. The control channel is feasible with public egui 0.37 APIs (Plugin hooks, AccessKit, `ViewportCommand::Screenshot`).
Notes for R5-07: screenshot read-back completes on a later frame, so keep requesting repaints while waiting; do not
call `ctx.viewport_id()` in `output_hook` (record it in `input_hook`); the channel has **no auth**: it must be gated
by an env/flag and carry a token. The OS-path screenshot (`screencapture -x`) captures the whole private desktop,
so tests should use the egui path.

## NOT VERIFIED

| Item | Command / reason |
|---|---|
| Headless CI (Linux xvfb, Windows/macOS hosted runners) | `xvfb-run -a ./rs5_app & ./rs5_client` on Linux; hosted runners unavailable here |
| Windows / Linux behaviour | same commands on those OSes |
| Native OS-level input injection as an alternative | `rs3_inject` works (CGEvent) but was not wired into the channel |
