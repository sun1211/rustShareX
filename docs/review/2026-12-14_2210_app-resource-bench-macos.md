# App resource bench (macOS, e2e build): start-up, idle, active, back to idle

Date: 2026-12-14 · Branch `rust_migrate` @ `fb16511a` · Binary: `target/e2e/sharex-desktop` (profile `e2e`; no Rust source
is newer than the binary) · Machine: Apple M1, 8 cores, 16 GB, macOS 27.2.1.

This is a **measurement report, not a gate**. `cargo xtask budget` only times the imaging libraries (criterion); the app
level bench of card R9-16 (`apps/desktop/benches`, `cargo xtask budget --app`) does not exist yet. This run drove the real
binary through the control channel and read the kernel's counters of the app process. Budgets quoted are those of
`docs/architect.md` §16.

## 1. What can go wrong, and what to do

| # | Problem | Evidence | What to do |
|---|---|---|---|
| 1 | **Every capture keeps its memory.** 35 captures (15 × 1080p, 15 × 4K, 5 × 5760×2160) took the footprint from 172 to **1997 MB**, and it stayed at 2001–2005 MB for the 5+ minutes watched afterwards. | §5.1: a 4K capture keeps 34–97 MB (average about 68 MB). After 6 captures 197 MB was GPU-owned memory = 6 × 32.8 MB = exactly one 3840×2160 RGBA frame per capture, and about 318 MB was large heap blocks. `tasks.clear` freed nothing; `state.inspect` showed no blobs and no documents. With the main window hidden the result was the same (574 MB), so it is **not** the main window's thumbnail list. | Find who still holds the full frame or a full-size texture once the task ends (capture bridge, toast preview, task thumbnail). Downscale before uploading a texture and drop the frame with the task (architect §16: "images released after use"). Add a soak test: N captures must grow the footprint by less than a named bound. |
| 2 | **The capture toast burns CPU for about 4 s.** | §5.1: one 4K capture = 0.8 s at about 95 % of a core, then about 4 s at 25–40 %. Over 6 captures with the main window visible the toast cost 16, 102, 24, 103, 100, 101 % of a core; with the main window hidden a steady 24–28 %. The 35-capture phase averaged 103 % over 155 s. | Profile the toast repaint (Perf layer). `Shell::schedule_repaint` asks for a frame only at toast expiry, at a pending timer, or while a progress animation runs, so something else seems to force continuous frames (not traced); with the main window visible the cost also seems to grow with the task list. |
| 3 | **The editor gives memory back slowly and only partly.** | 4K editor session: footprint 70 → 395 MB (peak 472 MB). After `editor.close` it stayed at 379 MB, fell to 293 MB about 66 s later, and to 202.5 MB about 146 s later. It stayed at 203–210 MB (+133 MB over the pre-editor 70 MB). | Release the editor's textures and buffers when the window closes instead of on idle timers. |

Not a problem: **idle and tray CPU**. An early short run showed 30–65 % CPU in the tray state. That was only the toast that
appears when the window hides; over the full 60 s the tray state used 0.01 % CPU.

## 2. Verdict against the architecture budgets (§16)

| Budget | Measured | Verdict |
|---|---|---|
| Idle CPU ≈ 0 % | 0.01–0.05 % in every steady idle phase | **PASS** |
| Start → ready < 400 ms (budget is for Windows) | median 395 ms (347–427); control port up at 293 ms | Borderline; other OS |
| Idle memory after start < 80 MB (macOS footprint) | 96–98 MB right after start; 70 MB once the idle release ran | **FAIL** at start, PASS later |
| Memory 5 min after a 4K heavy session < idle + 30 MB | editor: 203 MB vs 70 MB idle (+133 MB); captures: 2005 MB vs 167 MB (+1838 MB) | **FAIL** (both) |
| Hotkey → overlay < 150 ms | not measured (the region overlay needs the real screen) | NOT VERIFIED |
| 4K region → clipboard < 300 ms | not measured; monitor capture → file on disk was 0.16 s (1080p), 0.49 s (4K), 0.66 s (5760×2160) | NOT VERIFIED |
| Editor pointer move, 4K, 50 annotations < 8 ms | not measured | NOT VERIFIED |

## 3. Start-up (5 launches, warm disk cache, no fixture)

| # | Control port up (ms) | Ready: settled + main window drawn (ms) | CPU s to ready | Footprint at ready (MB) | Footprint +3 s (MB) | RSS +3 s (MB) | Peak footprint (MB) | Threads | FDs |
|---|---|---|---|---|---|---|---|---|---|
| 1 | 243 | 347 | 0.24 | 97.1 | 104.4 | 179.6 | 108.4 | 24 | 45 |
| 2 | 281 | 383 | 0.26 | 97.0 | 104.9 | 178.2 | 108.4 | 27 | 45 |
| 3 | 322 | 427 | 0.26 | 97.4 | 97.6 | 177.5 | 98.5 | 24 | 45 |
| 4 | 293 | 397 | 0.26 | 97.5 | 97.8 | 177.7 | 98.7 | 27 | 45 |
| 5 | 301 | 395 | 0.27 | 97.5 | 97.8 | 177.7 | 98.4 | 24 | 45 |

Median: control port up 293 ms, ready 395 ms, footprint +3 s 97.8 MB, RSS +3 s 177.7 MB. "Ready" = `app.settle` is idle **and**
the main window has a UI tree (`app.settle` alone can return before the first frame exists).

## 4. Sessions, phase by phase

CPU is a percentage of one core. "Footprint" is the macOS physical footprint (the number the §16 budget names); RSS is the
resident size. Wakeups are interrupt wakeups per second; energy is the kernel's billed energy.

### 4.1 Session A: no fixture (idle baseline, UI, 4K editor, tray)

| Phase | s | CPU avg % | CPU p95 % | CPU peak % | Footprint start → end (MB) | Footprint max (MB) | RSS end (MB) | Wakeups/s | Energy (mW) | Threads | FDs |
|---|---|---|---|---|---|---|---|---|---|---|---|
| idle 1: fresh start, window open | 59.8 | 0.27 | 0.1 | 11.2 | 98.3 → 96.3 | 116.0 | 111.6 | 3.2 | 0.2 | 24 | 45 |
| **active:** UI navigation and 4 tool windows | 6.9 | 23.05 | 42.1 | 43.6 | 96.7 → 102.1 | 108.4 | 124.3 | 107.5 | 5.8 | 27 | 45 |
| cool-down: first 10 s after UI use | 9.9 | 0.04 | 0.1 | 0.1 | 102.1 → 97.8 | 102.1 | 124.0 | 3.0 | 0.0 | 23 | 45 |
| idle 2: steady, after UI use | 59.8 | 0.01 | 0.0 | 0.1 | 74.1 → 69.6 | 74.1 | 121.2 | 2.4 | 0.0 | 22 | 45 |
| **active:** editor on a 4K picture | 5.1 | 65.63 | 91.5 | 95.2 | 143.6 → 395.0 | 471.8 | 410.5 | 567.7 | 9.4 | 25 | 45 |
| cool-down: first 10 s after the editor | 9.7 | 0.03 | 0.1 | 0.1 | 395.0 → 379.5 | 395.0 | 407.8 | 3.2 | 0.0 | 23 | 45 |
| idle 3: 10–70 s after the editor | 59.8 | 0.02 | 0.0 | 0.2 | 384.0 → 379.4 | 384.0 | 407.8 | 2.4 | 0.1 | 21 | 45 |
| idle 4: 70 s – 5 min after the editor | 229.9 | 0.01 | 0.0 | 0.5 | 293.3 → 202.7 | 293.3 | 229.4 | 2.3 | 0.0 | 22 | 45 |
| **active:** hiding the window to the tray | 0.8 | 34.06 | – | – | 204.1 → 204.0 | 204.1 | 229.9 | 69.1 | 0.4 | 23 | 45 |
| tray: first 15 s (toast on screen) | 14.7 | 17.05 | 33.6 | 34.2 | 203.9 → 202.7 | 203.9 | 229.9 | 35.2 | 0.0 | 22 | 45 |
| tray: steady idle | 59.7 | 0.01 | 0.0 | 0.0 | 203.4 → 203.5 | 203.5 | 176.0 | 2.3 | 0.0 | 22 | 45 |
| idle 5: window restored, steady | 29.8 | 0.04 | 0.1 | 0.7 | 204.2 → 203.5 | 204.3 | 176.0 | 3.0 | 0.0 | 23 | 45 |
| **active:** opening settings and history windows | 4.6 | 13.21 | 22.0 | 22.2 | 204.7 → 211.2 | 211.2 | 185.8 | 81.6 | 2.1 | 24 | 45 |
| cool-down: first 10 s after opening windows | 9.8 | 0.02 | 0.0 | 0.1 | 211.2 → 210.0 | 211.2 | 185.7 | 2.7 | 0.0 | 23 | 45 |
| idle 6: 6 windows left open | 60.0 | 0.01 | 0.0 | 0.1 | 211.7 → 210.3 | 211.7 | 185.9 | 2.3 | 0.0 | 23 | 45 |

Other values of this session: ready at 415 ms; `editor.open` to picture shown 1432 ms; footprint with the editor open
406.6 MB; lifetime peak footprint 475.3 MB; restore from tray (double-click) 116 ms; no child processes at the end.
The six windows left open were Application settings (all 12 pages visited), Hotkey settings, Task settings, Destination
settings, History and Image history; none of them has a close command, so they could only be measured last.

### 4.2 Session B: two fixture displays (1920×1080 and 3840×2160), 35 captures

| Phase | s | CPU avg % | CPU p95 % | CPU peak % | Footprint start → end (MB) | Footprint max (MB) | RSS end (MB) | Wakeups/s | Energy (mW) | Threads | FDs |
|---|---|---|---|---|---|---|---|---|---|---|---|
| idle 1: fresh start, window open | 29.9 | 0.06 | 0.1 | 1.2 | 167.9 → 167.2 | 168.0 | 246.8 | 3.8 | 0.0 | 23 | 45 |
| **active:** 35 captures | 155.1 | 103.44 | 108.9 | 111.1 | 172.5 → 1996.6 | 2002.0 | 904.9 | 203.9 | 1.7 | 22 | 45 |
| cool-down: first 10 s after captures | 9.7 | 0.02 | 0.0 | 0.0 | 1996.6 → 1995.0 | 1996.6 | 716.4 | 2.8 | 0.0 | 21 | 45 |
| idle 2: 10–70 s after captures | 60.0 | 0.05 | 0.0 | 2.5 | 1995.9 → 1998.6 | 2002.6 | 596.6 | 2.5 | 0.0 | 21 | 45 |
| idle 3: 70 s – 5 min after captures | 229.6 | 0.01 | 0.0 | 0.1 | 2005.3 → 2001.2 | 2005.3 | 573.2 | 2.3 | 0.0 | 21 | 45 |
| **active:** hiding the window to the tray | 0.8 | 34.64 | – | – | 2005.7 → 2009.8 | 2009.8 | 581.4 | 87.8 | 1.0 | 24 | 45 |
| tray: first 15 s (toast on screen) | 14.8 | 22.40 | 33.7 | 35.9 | 2009.8 → 2002.5 | 2009.8 | 448.6 | 53.7 | 1.3 | 24 | 45 |
| tray: steady idle | 59.7 | 0.18 | 1.2 | 4.6 | 2003.3 → 2004.4 | 2004.4 | 446.4 | 3.5 | 1.4 | 23 | 45 |

The fixtures' PNGs are decoded and held by the fake capturer, which is why this session starts at 167 MB instead of 97 MB.
Lifetime peak footprint 2050 MB. At every phase end the only open window was `main` (and none while hidden); no child
processes.

Capture latency, trigger → file on disk (`engine.execute` of `capture.monitor` / `capture.fullscreen`, save-only after
capture settings), all 35 captures:

| Capture | Count | Trigger → file (ms) | Trigger → app idle (ms) |
|---|---|---|---|
| 1080p monitor (1920×1080) | 15 | 134–171 | about 4160–4210 (toast on screen) |
| 4K monitor (3840×2160) | 15 | 454–505 | about 4490–4540 (first one 512) |
| Both displays (5760×2160) | 5 | 641–665 | about 4670–4690 |

## 5. Follow-up experiments (same binary, fixtures as in 4.2)

### 5.1 The capture path in isolation

| Experiment | Result |
|---|---|
| One 4K monitor capture, CPU sampled every 250 ms | 0.8 s at about 93 % of a core; then about 4 s at 22–41 %; then exactly 0 %. Footprint 167.5 → 246 MB (+78 MB), 241 MB after the toast. |
| Footprint after each of 8 more 4K captures, one at a time, settled | 241.5, 327.0, 361.4, 458.7, 492.6, 558.6, 626.0, 723.3, 789.1 MB. Per capture: 85.5, 34.4, 97.3, 33.9, 66.0, 67.4, 97.3, 65.8 MB (1–3 × the 33 MB frame). |
| `tasks.clear`, then 90 s idle | footprint 784.4 MB before, 784.4 MB after both. `state.inspect`: `blobs: []`, `documents: []`. |
| 6 × 4K captures, main window **visible**: toast CPU in the 3 s after each capture | 16, 102, 24, 103, 100, 101 %. |
| 6 × 4K captures, main window **hidden to the tray** | toast CPU 26, 24, 27, 28, 25, 25 %. |
| `footprint -p` after 6 × 4K captures, main visible | 573 MB total: Malloc Large 318 MB, graphics-owned 197 MB, Malloc Small 41 MB. |
| `footprint -p` after 6 × 4K captures, main hidden | 574 MB total: Malloc Large 318 MB, graphics-owned 198 MB, Malloc Small 43 MB. |

197 MB ÷ 6 = 32.8 MB = 3840 × 2160 × 4 bytes. Same memory with the main window hidden means the retention sits in the
capture path itself (the toast preview, a task thumbnail or the pipeline), not in the main window's list. Which of
those it is was **not** established.

### 5.2 Memory timeline

Session A (idle, UI, editor): 97.7 MB (idle) → 69.6 MB (about 15 s after the UI phase ended) → 395 MB (editor open) →
379 MB (closed) → 293 MB (+66 s) → 202.5 MB (+146 s) → 203–210 MB (tray, restore, windows). Session B (captures):
167 MB → 423 MB after the 15 1080p captures (about 61 s into the phase, roughly 17 MB per capture) → 1997 MB after all
35 → 2001–2005 MB for the next 5+ minutes.

## 6. Method

- **Launch** like `crates/e2e-client/src/session.rs`: env `SHAREX_PERSONAL_FOLDER` (fresh temp folder),
  `SHAREX_CONTROL_PORT`, `SHAREX_CONTROL_TOKEN`, `SHAREX_E2E_SHELL_STUB=1`, `SHAREX_DOCUMENTS_FOLDER`,
  `SHAREX_E2E_PARENT_PID`; args `-multi -NSAppSleepDisabled YES` (the harness's App Nap workaround, so App Nap was
  off). Session B also set `SHAREX_E2E_FAKE_CAPTURE` to a generated two-display layout (display 1 1920×1080, display 2
  3840×2160, fixed-seed gradient + noise + flat blocks as PNG).
- **Sampling:** `proc_pid_rusage` (rusage v4) and `proc_pidinfo` every 250 ms: physical footprint, RSS, user + system CPU
  time (converted from mach ticks), wakeups, billed energy, threads, file descriptors. Each reading carries the name of
  the phase; CPU % of a phase = CPU time delta ÷ wall time delta; p95 and peak use 1 s windows.
- **Idle phases make no control-channel call** except one probe after the phase (open windows through
  `window.state {viewport}`, busy state through `app.settle`, not counted in any phase).
- **Cross-check** against the `footprint` command: ready 98 vs 97.5 MB, end of session A 211 vs 211 MB, end of
  session B 2005 vs about 2005 MB.
- **Active steps:** 5 cycles of the 7 sidebar pages plus a theme toggle twice; `tools.hash`, `tools.qr`,
  `settings.backup`, `ocr.packs` opened and closed by command; `editor.open` of a 3840×2160 PNG, 30 wheel-in + drag,
  30 wheel-out; 35 `capture.*` calls (after-capture: save only); `window.close` to hide to the tray and a tray
  double-click to restore (a single click is the Region capture action).

## 7. Limits of this report

- **E2E build, not a release build.** Profile `e2e` = release optimisations + debug assertions, plus the control-channel
  thread and fake platform back-ends. Absolute numbers will differ a little from a plain release.
- **Fake capture.** Captures read PNG fixtures; the real macOS screen-capture path was not run.
- **One machine, one run per session**, warm disk cache (no `purge`), idle watches of at most 5 minutes (no hours-long soak).
- The control channel and the harness's "every window is focused" reporting are e2e behaviours.

## 8. NOT VERIFIED (commands for the owner)

| What | Command |
|---|---|
| Numbers on a plain release build (start-up, idle) | `cargo build --release -p sharex-desktop`, then start `target/release/sharex-desktop`, wait 60 s, run `footprint -p <pid>` and `ps -o %cpu,rss -p <pid>` |
| Real screen-capture path memory and latency | run the app on real screens with Screen Recording granted and repeat the 35-capture step by hotkey |
| Soak over hours, memory growth trend | card R9-16 (`cargo xtask budget --app`, not built yet) |
| Root cause of findings 1–3 | profile with the `SHAREX_PERF=1` Perf layer and `leaks <pid>` / `vmmap -summary <pid>` on a build with the debug entitlement |
| Hotkey → overlay, 4K region → clipboard, editor pointer move budgets | R9-16 benches (need the region overlay) |

The driver scripts and the raw samples (`results-all.json`, about 200 KB with a 1 s timeline) were run from a temporary
folder and are **not** in the repository.
