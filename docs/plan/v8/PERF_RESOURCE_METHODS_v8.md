# Performance and resource optimization: how we do it

Source: plan v6/v7 work on `rust_migrate` (up to 2026-12-24). Numbers and evidence: `docs/plan/v6/rev7/REPORT.md`,
`docs/review/2026-12-23_2152_app-resource-final-release-macos.md`. Only macOS (Apple M1) has been measured.

## 1. The loop for one change

1. **Set the target first.** A gate with a number: metric, state, hard limit, goal (`xtask/budgets/resource.toml`, `docs/architect.md` §16).
2. **Measure** the release build as it is. No number, no change.
3. **Analyze** until one cause is named with evidence.
4. **Write the test** from the spec and see it fail.
5. **Implement** the smallest change.
6. **Verify**: break it on purpose (the test must fail), then A/B real runs.
7. **Keep or revert.** No measured gain means revert, and write down why.

## 2. What to measure

| Area | Metrics | Gates |
|---|---|---|
| Memory | physical footprint: tray idle, +5 s, after a session, window open, after 50 window cycles | T1a–T1e |
| CPU idle | CPU time over 5 min, wake-ups/s, frames drawn with no input, threads | T2a–T2d |
| Latency | start to tray, start to window, wake, hotkey to overlay | T3a–T3e |
| Start cost | CPU time in the first 5 s | T3f |
| Size | binary, gzip, xz, `.app`, ratchet | T4a–T4d |

Use *physical footprint*, not RSS. Read it in bytes.

## 3. Check (measure)

```sh
cargo build --release -p sharex-desktop
cargo xtask resource --scenario <name> --runs <n> --bin <binary> --commit <id> --out <dir>
cargo xtask resource --check --out <dir>        # run from the repo root
```

| Scenario | For |
|---|---|
| `size` | binary and compressed size |
| `start-silent`, `start-window`, `wake-main` (10 runs) | start and wake latency |
| `hotkey-real` (10 runs, needs `RR_TOOLS`) | hotkey to overlay, split into hops |
| `idle-real`, `idle-window` (3 runs, about 5 min each) | footprint, CPU, wake-ups, threads |
| `soak-real`, `peak-real` (3 runs) | growth after use, peak memory |

Rules for numbers that can be trusted:
- Release build, empty `HOME` / fresh personal folder. A new release binary can otherwise stop on a Keychain dialog.
- Medians: 3 runs for memory and CPU, 10 for latency. Repeat the set; accept ±10 %.
- Do not compile or run tests while measuring. Record the load. A busy machine means the result is marked `loaded`
  (a `loaded` pass on a time is usable, a `loaded` fail is not final).
- Compare two binaries **interleaved** (A, B, A, B), not all A then all B.
- Keep one binary per commit, so an old number can be re-taken.

## 4. Analyze

| Question | Tool |
|---|---|
| Where is the memory? | `footprint -p <pid>`, `vmmap`, `heap`; diff two states (cycle 2 vs cycle 50) |
| Who allocates big blocks? | build with `--features alloc-trace`, set `SHAREX_ALLOC_TRACE_FILE` |
| Where does the time go? | perf marks (`SHAREX_PERF`, `SHAREX_PERF_FILE`): split a latency into hops and fix the biggest one |
| Why is idle CPU not zero? | frame counters (`idle_frames`), `sample <pid>`, wake-ups per second |
| What makes the binary big? | per-crate and per-asset size; build variants and compare bytes |

Method: write the hypothesis, run the cheapest experiment that can prove it **wrong**, and keep the raw output.

## 5. Implement: methods used here

| Method | Result measured |
|---|---|
| Build the UI (window, GPU, egui context) only when a window is wanted; drop it after 60 s (ADR 0024) | tray footprint 40.6 → 26 MB; +15 MB remains after the first window |
| Own frame loop instead of `eframe` | made the lifecycle possible |
| Remove the framework's 100 ms repaint delay for hidden windows | hotkey receipt 101 ms → 0.4 ms |
| Load translation catalogs lazily | footprint median 40.6 → 37.9 MB |
| Compress the embedded emoji table | binary −6.85 MB; +11 MB heap on first use |
| `opt-level = "s"` for chosen crates, drop unused fonts | binary −0.56 MB and −0.37 MB |
| Never hold an `egui::Context`; repaint only for a reason; no polling loops | enforced by `cargo xtask resource-rules` |

Tried and **not** kept (no gain): start-up overlap steps, a QoS change (made the hotkey 261 ms slower),
`malloc_zone_pressure_relief` (freed 0 bytes), clearing Skia caches (already 0).

## 6. Verify and test

| Layer | Command | Proves |
|---|---|---|
| Unit / integration | `cargo test --workspace` | pure logic: state machines, timers, parsers |
| E2E on the real app | `cargo xtask e2e [--lifecycle] --suite <name>` | behaviour, including from the state with no UI |
| Idle and release cases | `cargo xtask e2e --suite idle_frames`, `--quiet --suite idle_release` | no frames at rest; memory returns |
| Leak soak | `--suite ui_lifecycle` | 50 cycles: footprint, threads, descriptors |
| Static guards | `cargo xtask ci` (layers, comments, resource-rules, ...) | the rules stay true |
| Real run | `cargo xtask resource ...` on the release build | the actual number |

- **Break-it:** undo the fix or inject a leak; the test must go red. A test never seen red is not evidence.
  Check the injected fault is real: the compiler removed an unused leaked allocation and the soak stayed green.
- An e2e pass is not a resource number, and a green `ci` is not "done".
- What you cannot run is **NOT VERIFIED**, written with the exact command.

## 7. Lessons

- Measure at the real state: an early "tray idle" baseline had the start screen open, so it was not the tray state.
- Check the instrument: two "slow" results were a misread gate and a script missing a variable.
- A visual failure may be the display layout. Re-run the old commit in a clean worktree before blaming the change.
- Exact-equality limits on threads and descriptors can flake by one. Keep the limit from the spec; investigate, do not loosen it silently.
- A faster number can hide a behaviour change (focus, parity). Check what the user sees as well as the timing.
- One `CARGO_TARGET_DIR` per worktree, or you may test a stale binary.

## 8. Still open (starting point for the next plan)

- Size gates fail by about 4.6 MB; start to tray is about 230 ms against 200 ms.
- Idle CPU, wake-ups, threads, growth and peak have no final number (need a quiet machine).
- +15 MB after the first window (lever not tried: accessory activation policy).
- Windows and Linux: nothing measured.
