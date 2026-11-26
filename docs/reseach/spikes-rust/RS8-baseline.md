# RS8: start-up, memory and size baseline vs `$TS` (card R0-17)

Machine: macOS 27.2.1, Apple silicon arm64, Rust 1.100.0, release builds (`opt-level 3`, thin LTO, strip). Spike: `spikes/rs8-baseline/`
(own workspace; harness `measure.py`). Method: spawn the process, wait for the `TRAY_READY_MS` line (wall time from spawn, so it includes
process start and dyld), wait 3-5 s, sample RSS and `footprint` (phys_footprint, the Activity Monitor "Memory" figure) of the whole
process tree, then sample CPU for 6-8 s while idle. Each row is 5 runs.
```
cd spikes/rs8-baseline
cargo build --release                                                  # eframe wgpu + tray-icon + 2 parked overlay viewports
cargo build --release --features skia --target-dir target-skia         # + skia-safe 0.158 (4K raster surface drawn at start)
cargo build --release --no-default-features --features glow --target-dir target-glow
python3 measure.py TRAY_READY_MS 3 6 -- ./target/release/rs8-baseline hidden     # or `visible`
(cd electron-probe && npm install && node node_modules/electron/install.js)
python3 measure.py TRAY_READY_MS 5 8 -- electron-probe/node_modules/electron/dist/Electron.app/Contents/MacOS/Electron electron-probe
```

## 1. Rust skeleton (this is only a skeleton: no history DB, no features, no real UI)
`hidden` = main window not shown at start (tray app), `visible` = main window shown.

| Variant | Mode | Spawn → tray (ms, 5 runs) | RSS (MB) | Footprint (MB) | Idle CPU | Binary |
|---|---|---|---|---|---|---|
| eframe wgpu | hidden | 354 (first, cold) 137 145 137 156 | 95-97 | 28-30 | 0.0-0.17 % | 8.7 MB |
| eframe wgpu | visible | 136 136 136 138 146 | 96-97 | 29-30 | 0.0-0.17 % | 8.7 MB |
| eframe glow | hidden | 185 148 152 181 153 | 102-103 | 119-127 | 0.0 % | 5.0 MB |
| eframe glow | visible | 253 211 247 309 227 | 91-103 | 119-125 | 0.0 % | 5.0 MB |
| wgpu + skia (4K raster surface touched) | hidden | 495 (first after build) 144 141 141 142 | 96 (once 128) | 28-29 (once 61) | 0.0 % | 10.3 MB |
| wgpu + skia | visible | 140 139 146 138 144 | 96 (3 of 5: 128) | 29 (3 of 5: 61) | 0.0-0.17 % | 10.3 MB |

Also printed by the app: first frame 199 ms and overlays declared at 249 ms (hidden) after `main()` in the single run shown in the log.
Observations:
- Start → tray is 136-156 ms warm for wgpu; the first run after a build is 350-500 ms (cold disk cache). The target < 400 ms holds warm and is borderline cold.
- Idle CPU is ~0 %: eframe repaints only on demand with two parked overlay viewports declared every frame.
- wgpu footprint is 4x smaller than glow on macOS (29 vs 119-127 MB); RSS is similar because RSS counts shared system frameworks. Use footprint as the macOS memory metric.
- Linking skia costs ~1.6 MB in this skeleton (only the raster surface is referenced; real use pulls more) and no start-up time. Drawing one 4K surface leaves
  +32 MB footprint in 3 of 5 runs, i.e. the allocator does not always return a 33 MB buffer: images must be released explicitly and measured in R2.
- Overlays created hidden cost nothing measurable at idle here. RS1 (ADR 0004) covers show latency.

## 2. `$TS` reference (Electron)
Real `$TS` v1.1.0 was **not built** on this Mac (no packaged app, no Electron binary in the worktree, native modules would need a full build): NOT VERIFIED.
Command for the owner: `cd <ts worktree> && pnpm install && pnpm --filter desktop bench` and `pnpm --filter desktop bench:long` (start → tray, idle, soak).
Reference figures quoted from `docs/issue/002` and `005` (Windows ~1 s to window; macOS footprint ~240 MB idle, ~440 MB after soak) are the ones in architect §16, not remeasured.

As a **lower bound** I measured a minimal Electron 45.2.1 probe (the version `$TS` uses): tray + hidden main window + 2 hidden transparent
overlay windows and nothing else (`electron-probe/`). The real app does strictly more, so its numbers are higher:

| Variant | Spawn → tray (ms, 5 runs) | Processes | RSS (MB) | Footprint (MB) | Idle CPU | On disk |
|---|---|---|---|---|---|---|
| Electron 45.2.1 probe | 198 198 197 233 330 | 6 | 523-529 | 119-132 | 0.0-0.12 % | 258 MB (`Electron.app`, unpacked) |
| Rust skeleton (wgpu) | 136-156 (warm) | 1 | 95-97 | 28-30 | ~0 % | 8.7 MB binary |

Even the empty Electron shell is ~4.3x the footprint, 5.4x the RSS and ~30x the disk size of the Rust skeleton. Tray-ready is only 1.3-1.5x faster:
the large wins are memory and size, not start-up on this machine.

## 3. §16 budget check (proposal; the owner approves)
| Metric | Architect §16 target | Skeleton evidence | Proposal |
|---|---|---|---|
| Start → tray | < 400 ms (Windows) | 136-156 ms warm, 350-500 cold (macOS) | keep; Windows NOT VERIFIED |
| Idle memory after start | < 80 MB (footprint) | 29 MB footprint, 96 MB RSS (empty skeleton) | keep but name the metric: footprint on macOS, private working set on Windows; re-measure with real UI/history DB/fonts (Noto non-CJK 1.2 MB) |
| Memory after 4K heavy session | < idle + 30 MB | one 4K RGBA buffer = 33 MB; not always returned | keep; needs the R2/R5 pipeline: NOT VERIFIED (soak of 100 4K captures not run) |
| Idle CPU | ≈ 0 % | 0.0-0.17 % | keep |
| Installer size | < 40 MB | 8.7-10.3 MB binary, + fonts 1.2 MB, + ORT dylib 35 MB optional, FFmpeg separate | keep; real installer not built |

`docs/architect.md` §16 is **not edited** here (outside the allowed paths); the table above is the proposed content.

## NOT VERIFIED
- `$TS` real v1.1.0 start → tray, idle, 100-capture soak on this Mac, and everything on the Windows reference machine:
  commands in §2; Rust: `python3 measure.py TRAY_READY_MS 3 6 -- <binary> hidden` on Windows (the `footprint` tool is macOS only: use Process Explorer private bytes).
- Rust memory after 100 4K captures and the first-hotkey → overlay time (needs R2 capture, RS1 for overlays).
- Installer size (no packaging step exists yet).
