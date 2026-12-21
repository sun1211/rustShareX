# ShareX (Rust): current implementation and resource benchmarks

**Branch** `rust_migrate` · **HEAD when written** `5b3e9c45` (release numbers are of build `6850a566`; every commit after it changes tests or docs, or an e2e-only counter, so they describe HEAD) · **Date** 2026-12-21 · **Machine** Apple M1, macOS 27.3

This report is for your own review. It states what was measured, with which tool, on which build, and where the evidence file is. Anything not measured is listed as such (§11). It does not say the work is finished: it is not (§12).

---

## 1. The four targets against the code today

Targets of the owner (2026-12-15), plan `docs/plan/v6/PLAN_v6_improve_resource_consume.md` §0.1.

| # | Target | Hard gate | Goal | Measured now (HEAD) | Verdict |
|---|---|---|---|---|---|
| T1 | RAM, tray idle (physical footprint) | ≤ 40 MB | < 30 MB | **40 / 41 / 40 MB** (3 runs of 5 min, one per run); 9 earlier 5-minute runs: 40 (six), 41 (three) | Hard gate **at the limit**, no margin (one run read 41). Goal **not met** (10 MB over). |
| T2 | No CPU when idle | ≤ 0.05 % CPU, ≤ 1 wake-up/s, 0 frames | ≤ 0.01 %, ≤ 0.2/s | CPU **0.0033 %** median (0.0133 / 0.0033 / 0.0033), wake-ups **0.01/s**, frames **0** | **Met**. One exception: a window covered by another app still draws (§5.3). |
| T3 | Start-up and idle → active | ≤ 200 ms (p50 of 10); overlay ≤ 150 ms | ≤ 120 ms | start → tray **227.7 ms**; second launch → main window first frame **143.6 ms**; hotkey → overlay **not measured on HEAD** (397.6 ms at last measurement) | Start-up **not met**. Idle → active (window) met on the hard gate. Overlay **not met** at last measurement. |
| T4 | Bundle on disk | no growth; ≤ 38 MB binary | ≤ 30 MB | stripped binary **49.93 MB**; gzip 21.82 MB; xz 14.58 MB | **Not met** (11.9 MB over). "No growth" met: +0 bytes this session. |

In one sentence: **T2 is met, T1 is met only at its limit, T3 and T4 are not met.** The same sentence held on 2026-12-19 (`docs/plan/v6/target-verdict/README.md`); the work since then fixed idle-frame sources and two memory-growth owners but did not move T1, T3 or T4 (§8).

---

## 2. What the implementation is

A native Rust port of ShareX (the Windows screen-capture, upload and annotate tool; the original is C#, the first port is the TypeScript/Electron app on branch `main`). It runs in one process. **Only macOS has a native platform implementation** (`crates/platform/src/native/macos`); on any other OS every platform call answers `Unsupported` (`native/unsupported.rs`), so Windows and Linux builds compile but do nothing yet. Only macOS was measured.

### 2.1 Size

| Part | Rust lines (`src/` only) | Notes |
|---|---|---|
| `libs/` (31 capability libraries) | 174,044 | pure engines: JSON, config, name patterns, tokens, FFmpeg argv builders, history format, raster/imaging, effects, annotations, uploaders, SXCU, stitching, codecs, … |
| `features/` (7 core + 27 domain features + the catalog) | 153,113 | settings, notifications, capture, editor, tasks, upload, history, recording, tools, … |
| `crates/` (contracts, platform, kernel, shell, shell-core, ui-kit, control, plus the test helpers e2e-client and test-support) | 64,178 | `platform` 23,862; `ui-kit` 18,415; `kernel` 5,572; `e2e-client` 4,670; `shell` 3,807; `contracts` 2,657; `control` 2,139; `shell-core` 2,005; `test-support` 1,051 |
| `apps/` (desktop, cli, native-host) | 19,042 | `desktop` 14,642 is the composition root |
| Tests outside `tests/e2e` | 217,548 | unit and integration tests under `tests/` directories |
| `apps/desktop/tests/e2e` | 46,616 | 145 files, 143 suites |
| `xtask/` | 15,415 | the build and check tooling (§2.5) |
| **All `.rs` files in the repository** | **590,937** | `Cargo.lock` lists 924 packages |

### 2.2 Layers (rule: a crate depends only on layers below it)

From `docs/architect.md` §4–5 and `xtask/layers.toml`; `cargo xtask layers` and `boundaries` fail the build if a crate breaks them.

| Level | What lives there | Must never |
|---|---|---|
| L0 `crates/contracts` | ids, events, shared slice types, flags | contain logic |
| L1 `crates/platform`, `libs/*` | OS services behind traits (a macOS implementation, an `Unsupported` stub for other OSes, and fakes for tests); pure capability libraries | `libs` depend on kernel, features, UI or platform; OS-specific crates (`objc2`, `core-foundation`, `windows`, …) appear only in `platform` |
| L2 `crates/kernel` | dispatcher (one pipeline for every command), registry, store, undo, job runner (CPU and I/O pools), scheduler, inbox, event bus, effect runner, policy | contain feature logic |
| L3 `features/*`, `crates/shell-core` | the behaviour: core features (settings, notifications, recent, recovery, logs, appearance, permissions) and domain features (capture, editor, tasks, upload, history, recording, workflows, tools-*, …). `shell-core` is the shell without a UI toolkit | reference each other; reach `egui`, `eframe`, `winit` or `wgpu` (the "headless rule") |
| L4 `crates/ui-kit`, `crates/shell`, `features/catalog`, `crates/control` | egui widgets and theme tokens; the viewport registry and frame loop; the wiring of every feature; the test-only control channel | mutate domain state directly |
| L5 `apps/desktop`, `apps/cli`, `apps/native-host` | composition roots; the CLI runs commands without UI; the native host forwards browser messages | contain behaviour |

Project rules checked by code, not by review (`cargo xtask ci`): no UI decision inside egui drawing code (`ui-rule`, 287 files), every step commented (`comments`, 2,096 files), settings read only through allowed readers, no secrets in logs, every `$TS` test id traced to a Rust test (`trace`: 788 ids, 32 with open gaps), and the resource rules of §2.4.

### 2.3 Run-time model

- **UI stack:** `eframe` 0.37 / `egui` 0.37 with `wgpu` 30 (Metal) and `winit` 0.30.13; Skia (`skia-safe` 0.158) for imaging in `libs/raster`. One OS window per egui viewport (main, settings, editor, capture overlay per display, toast, recording bar, …).
- **Reactive drawing:** egui draws only when asked. Hidden viewports do not draw. Nothing may call `request_repaint` without a reason (the checks of §2.4).
- **Start up:** `-silent` shows the tray only. The kernel, features and shell are built, then the first frame; history database, update check and cleanup are jobs or timers after that.
- **Idle → active** has two paths today: a second launch of the app (or a tray click) wakes the running process, which shows its hidden main window; a capture hotkey grabs the screen and then shows the overlay windows.
- **Test builds** add a control channel (`crates/control`, `--features e2e`) so e2e cases can drive and inspect the real app. A release build must not contain it (invariant I14, checked by `cargo tree`).

### 2.4 What keeps the idle cost down (all enforced in code)

`cargo xtask resource-rules` (2,056 files scanned at the last run) fails the build on: a `file://` URI, a bare `request_repaint`, a stored `egui::Context`, and an idle-audit list. Earlier cards removed the known idle sources: a polling accept thread (CPU 0.11 % → 0.003 %), threads 20 → 9, a progress bar that asked for a frame of its own, polling in the video tools and the auto-capture UI, the scrolling hub waker and the network monitor. The one source still open is the covered-window case of §5.3.

### 2.5 Tooling that produced the numbers

| Command | Does |
|---|---|
| `cargo xtask resource --scenario <s> --runs N --bin <release binary> --out <dir>` | the benchmark harness: scenarios `idle-real`, `idle-window`, `start-silent`, `start-window`, `wake-main`, `size` (release build) and `wake-capture`, `soak-35` (e2e build); every start has an empty `HOME`; records `uptime` and the five busiest processes in each result file |
| `cargo xtask resource --check --out <dir>` | compares results with the hard gate and goal of each row (`xtask/budgets/resource.toml`) |
| `cargo xtask e2e [--suite X] [--quiet]` | runs the e2e suites against a real app and rewrites `apps/desktop/tests/e2e/E2E-REPORT.md` |
| `cargo xtask ci` | fmt, clippy, the checks above, the e2e suites, then `cargo test --workspace` |

### 2.6 Build profile

`[profile.release]`: `lto = "fat"`, `codegen-units = 1`, `strip = true`. A custom block allocator is in use (−2 to −3 MB footprint). `panic = "abort"` (−7.8 MB) was declined by the owner (D3), and the 9 MB emoji table is kept (D13).

---

## 3. How the numbers were taken

| Item | Value |
|---|---|
| Build measured | release build of commit `6850a566` (`cargo build --release -p sharex-desktop`), 49,933,728 bytes |
| Start | every launch with an **empty `HOME`**, so the app does **not** read the macOS Keychain. A start that reads the Keychain is slower and is **not** in these numbers. |
| State | `-silent`: tray only. The harness seeds the tray state (`ShowStartScreen` false, after-capture job "save to file") in every scenario except `idle-first-run`, so the clipboard is never written |
| Tool | `cargo xtask resource` (harness) reading `footprint -p <pid>`, `top`, `ps`, `vmmap` at +5, +15, +30, +60, +90 s and at the end of a 5-minute window |
| Units | footprint is in **MiB** (powers of 1024) and read in **whole MB** by `footprint`, so "40 MB" means 39.5 to 40.5. Binary sizes are decimal MB (bytes / 10⁶). |
| T1a | the highest footprint of the samples at +30 s, +60 s, +90 s and the end (≈ +5 min) |
| Counts | 10 runs for latency, 3 for the others; 3 + 9 runs for T1a because the median lies in the ±10 % band around the limit (the plan's borderline rule) |
| Displays | this Mac had **two** displays on (2560 × 1440 and 1080 × 1920); the 2026-12-19 baseline was taken with one |
| Load | **not a quiet machine** (rule N1: recorded, not refused): Finder at 68–80 % CPU during the whole pass, plus a code editor's helper processes, `WindowServer`, `mediaanalysisd`. This inflates latency by an unknown amount and may add noise to memory. Each result file carries its own `load` block. |

Evidence for §4–§6 is in `docs/plan/v6/rev6/evidence/I-01/`, `I-01-idle-real-5min/`, `I-01-ab-start/` and `docs/plan/v6/rev6/REPORT.md` section I-01. Paths written as `logs/…` or `evidence/…` in this report are under `docs/plan/v6/rev6/`.

---

## 4. Memory

### 4.1 Tray idle (T1a, T1b)

| Run | +5 s | +15 s | +30 s | +60 s | +90 s | +5 min | **T1a** | **T1b** |
|---|---|---|---|---|---|---|---|---|
| tool run 1 | 41 | 40 | 40 | 40 | 40 | 39 | **40** | 41 |
| tool run 2 | 41 | 41 | 41 | 41 | 40 | 40 | **41** | 41 |
| tool run 3 | 40 | 40 | 40 | 40 | 40 | 39 | **40** | 40 |

(MB, footprint, MiB; per run, from `evidence/I-01-idle-real-5min/idle-real.json`. T1a is the highest of the samples at +30 s, +60 s, +90 s and +5 min; T1b is the +5 s sample.) Further nine 5-minute runs of the same binary, read by hand from the console log `evidence/I-01/idle-real.txt` (a tenth died, §11): T1a **40 in six runs and 41 in three** (median 40).

| Reading | Value |
|---|---|
| Physical footprint, tray idle, settled | **40 MB** (gate ≤ 40, goal < 30) |
| Physical footprint at +5 s | **41 MB** (gate ≤ 60, goal ≤ 40) |
| `Malloc Large` (blocks ≥ 1 MiB) at any sample | 0 MB |
| Resident set (RSS), same runs | 81–118 MB (≈ 108–118 MB early, 81–86 MB at the end) |
| Threads at +5 s / +15 s … +90 s / end | 14 / 8–9 / 7–8 (T2d, the highest settled count, is 9) |
| Open file descriptors | 44, constant |

RSS counts pages of shared system libraries and mapped files and is far above the footprint; the gates use footprint (what macOS charges to the process). Both are shown so you can judge.

### 4.2 Main window open and idle (T1d)

`idle-window`, footprint 90 s after the start with the main window open: **47 / 48 / 54 MB** (gate ≤ 55, goal ≤ 45). RSS 80–121 MB; threads 7–8 at the end.

**One anomalous run** (run 3 of 3): footprint 53 MB at +5 s, **181 MB at +30 s**, 62 MB at +60 s, 54 MB at the end; CPU time **3.9 s by +30 s and 13.3 s by +90 s** (the two other runs: 0.34 to 0.57 s), while the 5-minute window after it read 0.00 % CPU. Cause **not found** (no crash, no second app; Finder and the editor's helper processes were busy). The median is the gate, so T1d is 48, but a transient of 130 MB and 13 s of CPU in the first 90 s of a window is unexplained and is the most important open item of §4. (Run 1 of 3 also read 0.19 % CPU in its window, 570 ms; it is the one `idle-window` run above 0.05 %.)

### 4.3 Growth after use (T1c): after captures and editor sessions

Gate: footprint after the session ≤ start + 3 MB (goal ≤ +1 MB). **Not measured on a release build** (§11). Measured on the **e2e build** (larger than release; the control channel and a fake display are in it), so use these only as relative figures:

| Case (e2e build) | Growth | Evidence |
|---|---|---|
| 7 captures, then 5 s rest | **+6.0 MB** (133.0 → 139.0 MB), frame counter 495 → 495 (0 frames) | `logs/U-11-idle-release.txt` |
| 35 captures only (3 batches) | **+10 / +8 / +11 MB** | `logs/F-03-captures-after-x3.txt` |
| editor sessions, A/B in one session, alternating | before the fixes **+80 / +88 / +70 MB** → after **+55 / +55 / +47 MB** (median 80 → 55) | `logs/F-03-editor-ab.txt` |
| editor sessions only, later batch of the fixed build | +65 / +66 / +65 MB (a different time, not comparable with the A/B rows) | `logs/F-03-soak-after-x3.txt` |
| captures + editor | +74 / +74 / +64 MB | same |
| editor-cycles case of the e2e suite (5 sessions) | **+114 MB** (S0 45 → 159); known FAIL against its 5 MB limit | `logs/U-11-idle-release.txt` |

The starting footprint S0 differs a lot between the cases (133 MB in the first row, 45 MB in the last); the cases start their own app in different states and the difference was not investigated here, which is one more reason to read the rows as growth, not as absolute size.
| `$BASE` (before any work), 35 captures | +226 MB (141 – 307) | `docs/plan/v6/app-resource-baseline-release-macos.md` |

What was found: the editor read and PNG-encoded the whole desktop picture to answer "is there a wallpaper" in every session, and copied the open session's picture every frame; both are fixed (`Malloc Large` 65 MB → 16 MB in 3 of 3 pairs, total −25 MB). The rest of the editor growth is memory the operating system charges to the process (font parse caches and graphics-owned footprint) and is not freed by our code. **T1c is not met on the e2e build in any of the cases.** (The e2e case `thirty_five_captures_grow_the_footprint_by_at_most_20_mb` passes, but its limit is 20 MB, not the 3 MB of the gate.)

---

## 5. CPU, wake-ups and frames

### 5.1 Tray idle, 5-minute window (T2a, T2b, T2d)

| Run | CPU in the 301 s window | Share | Wake-ups in 300 s |
|---|---|---|---|
| tool run 1 | 40 ms | 0.0133 % | 0 |
| tool run 2 | 10 ms | 0.0033 % | 3 |
| tool run 3 | 10 ms | 0.0033 % | 2 |
| nine hand-read runs | 0 – 110 ms | 0.0 – 0.0365 % | 2 – 8 |

| Gate | Hard / goal | Median | Verdict |
|---|---|---|---|
| T2a CPU share | ≤ 0.05 % / ≤ 0.01 % | **0.0033 %** | met (hard and goal; the highest single run, 0.0365 %, is under the hard gate) |
| T2b wake-ups per second | ≤ 1 / ≤ 0.2 | **0.01** | met |
| T2d threads at idle | ≤ 12 / ≤ 9 | **9** | met |
| T2c egui frames in 5 s idle | 0 | **0** | met (see §5.3) |

`top` reads 0.0 % CPU and power 0 throughout. Idle with the window open (`idle-window`): CPU 0.00 % median (runs: 0.19 %, 0.0033 %, 0.00 %), wake-ups 0.00 per s.

### 5.2 CPU spent at start (T3f)

CPU time from the start to +5 s: **0.32 / 0.33 / 0.35 s** over the runs of `start-silent` (gate ≤ 0.30 s, goal ≤ 0.15 s). Not met. With the window shown: 0.30 – 0.34 s. For where start-up time goes, see §6.2.

### 5.3 Frames while idle and the covered-window exception

The e2e suite `idle_frames` has 9 passing cases that assert **0 egui passes in 5 s** (or 0 frames while idle): 5 s after the start; a task waiting for its upload; six idle tool windows (video thumbnailer, video converter, video trimmer, GIF trimmer, auto-capture, scrolling capture); the paused network monitor. It counts passes through the control channel's `app.counters` (a real app, a real window). Two further cases are ignored: the toast-fade timing (quiet-only) and the covered window below.

**Exception, not fixed (card U-05):** when another application's window covers ours, the OS reports our window `occluded` and the app still draws: `60 passes in 5 s with the window covered by another app, 20 of them the main window's own` (`logs/R-01-e2e-green3.txt`). The cause is eframe's rule that a hidden root window is skipped only if no other window of the app counts as visible; parked hidden toast and dialog windows count. That case is in the suite as a known-FAIL, ignored case; it is closed only by the planned own window loop (design B, §12).

---

## 6. Start-up and idle → active

All numbers: `start-silent` / `start-window` / `wake-main`, 10 runs each, release build `6850a566`, empty `HOME`, load as in §3.

### 6.1 Latency table

| Gate | Moment measured | Hard gate | Goal | Min | **p50** | Max | Verdict |
|---|---|---|---|---|---|---|---|
| T3a | process start → tray ready (`tray_ready` mark) | ≤ 200 ms (p95 ≤ 250) | ≤ 120 | 215.1 | **227.7 ms** | 268.5 | **FAIL** |
| T3b | process start → first frame of the main window | ≤ 300 ms | ≤ 200 | 262.2 | **275.4 ms** | 327.5 | hard gate met at p50; the slowest start (327.5) is above 300 |
| T3c | second launch → main window first frame (the wake of a hidden main window) | ≤ 200 ms | ≤ 150 | 134.5 | **143.6 ms** | 167.5 | met, hard and goal |
| — | second launch process exits | — | — | 15.5 | 19.3 ms | 31.2 | exit code 0 in 10 of 10 |
| T3d | idle → active from a still-resident UI | ≤ 100 ms | ≤ 50 | — | **not measurable** | — | the state does not exist in the current design (needs design B) |
| T3e | real hotkey → first frame of the capture overlay | ≤ 150 ms | ≤ 100 | — | **not measured on HEAD** | — | see §6.3 |
| T3f | CPU from start to +5 s | ≤ 0.30 s | ≤ 0.15 | 0.32 | 0.33 s | 0.35 | **FAIL** |

### 6.2 A/B for the start latency (T3a), same session, alternating (this session's changes)

3 rounds × 10 starts each, `evidence/I-01-ab-start.sh`, files in `evidence/I-01-ab-start/`:

| Build | Round medians (ms) | Pooled median of 30 starts |
|---|---|---|
| `4adcb05f` (before this session's code changes) | 221.1 / 241.2 / 200.4 | **218.0 ms** |
| `6850a566` (HEAD release) | 213.2 / 215.9 / 224.5 | **217.6 ms** |

Verdict: **no change** (−0.4 ms against ±20 ms between rounds). One HEAD start read 718 ms (unexplained outlier, round 3). The same T3a figure moves between about 200 and 245 ms with the machine's state; **none of the six round medians is below 200 ms (the lowest is 200.4).**

Where the time goes (profile of the 2026-12-19 build, `docs/plan/v6/start-up-profile-macos.md`): about **130 of the 175 ms before `tray_ready`** are in eframe, winit, AppKit and Metal (≈ 70 ms CPU, most of the rest sleeping), before the application's code starts. Our own start-up work was already reduced by about 55 ms (display list) and 15 ms (child processes). The consequence recorded in the plan: **T3a cannot go below 200 ms under eframe**; eframe creates the root window and the GPU surface before the app's creator function runs (`eframe-0.37.0/src/native/wgpu_integration.rs:459-489`), so "tray first, no GPU" is impossible inside it.

### 6.3 Hotkey → overlay (T3e): two measurements that disagree

| Measurement | Build | State | p50 | Source |
|---|---|---|---|---|
| target verdict, 20 presses, script `rr5.zsh` | `482e40c0`, 2026-12-19 | tray, **one display on**, quiet machine | **235.6 / 236.8 ms** (max 252.0) | `docs/plan/v6/target-verdict/README.md` §3 |
| P-05 split marks, 10 presses, two passes | `4adcb05f`, 2026-12-20 | tray state (main window hidden), **two displays on**, a code editor's helper at 84 % CPU | **397.6 / 389.5 ms** | `docs/plan/v6/rev5/evidence/P-05-real-run.txt` (header), REPORT row N-25 |
| same binary as P-05 | `4adcb05f` | main window **open**, two displays | **113.0 ms** | same |
| `$BASE` | `48df4d2a` | tray | 246.7 ms | `docs/plan/v6/app-resource-baseline-release-macos.md` §1 |

The P-05 intervals (tray state): `pressed → received` 101.4 ms (flat; spread 1 ms; 0.4 ms with the window open), `grab` 87.4, `done → window_created` 65.5, `created → first_frame` 140.5 ms. The 236 ms and 397.6 ms figures differ in build, script, number of displays (1 against 2) and machine load, and they **have not been reconciled** (it is not known which of the four differences matters); both are above the 150 ms gate. A hidden root window running frames on a slow cadence is the working hypothesis (not proven). It was **not re-measured on HEAD** because the run shows full-screen overlays on both displays.

---

## 7. Binary and bundle (T4)

| Metric | Gate | Goal | `$BASE` (`48df4d2a`) | verdict build (`482e40c0`) | **HEAD (`6850a566`)** |
|---|---|---|---|---|---|
| T4a stripped binary | ≤ 38 MB | ≤ 30 | 54.45 | 49.87 | **49.93 MB** (49,933,728 B) |
| T4b gzip -9 | ≤ 17 MB | ≤ 11 | 23.24 | 21.80 | **21.82 MB** |
| T4b xz -9e | ≤ 11 MB | ≤ 9 | 15.22 | 14.57 | **14.58 MB** |
| T4c the `.app` bundle | ≤ binary + 2 MB | — | not measured | not measured | **not measured** (no `.app` is built) |
| T4d size ratchet | no growth | — | — | — | ok (+0 B vs `3755b37f`; limit +100 KB per card) |

Where the 49.9 MB is (Mach-O sections): `__TEXT.__text` **29.5 MB** (code), `__TEXT.__const` **14.4 MB** (read-only data tables), `__eh_frame` 2.1 MB, `__gcc_except_tab` 1.1 MB, `__DATA_CONST.__const` 1.2 MB, `__cstring` 0.36 MB. The 9 MB emoji table is part of the binary (kept by owner decision D13). Why it fell from 54.45 MB: fat LTO (−5.9 MB, owner-accepted) net of the custom allocator (+1.3 MB). What would close the 12 MB gap, and was declined or judged not worth it: compress or download the emoji table (−7 MB, D13), `panic = "abort"` (−7.8 MB, D3 = no), trimming Skia features (≤ 0.3 MB). **Under the accepted decisions T4a is not reachable.**

---

## 8. History: where each number came from

| Gate | `$BASE` (before any work, 2026-12-19) | after the E-cards (`482e40c0`, two sessions) | **HEAD (`6850a566`, 2026-12-21)** |
|---|---|---|---|
| T1a footprint, tray idle | 74 MB (57–75) | 40 / 40 | **40** (40–41) |
| T1b footprint at +5 s | 74 | 41 / 40 | **41** |
| T1d footprint, window open | 72 | 47 / 47 | **48** (47–54) |
| T2a CPU share | 0.1097 % | 0.0266 / 0.0033 % | **0.0033 %** |
| T2b wake-ups/s | 1.58 | 0.0033 / 0.01 | **0.01** |
| T2d threads | 20 | 9 / 10 | **9** |
| T3a start → tray (p50) | 266 ms | 212.6 / 201.1 (40 pooled: 212.9) | **227.7** (30-start A/B pool: 217.6) |
| T3b start → window | 310.2 | 272.5 / 273 | **275.4** |
| T3c wake → first frame | 145.2 | 155.1 / 126 | **143.6** |
| T3e hotkey → overlay | 246.7 | 235.6 / 236.8 | 397.6 / 389.5 (P-05, tray state); not re-measured |
| T3f CPU to +5 s | 0.31 s | 0.315 | **0.33** |
| T4a binary | 54.45 MB | 49.87 | **49.93** |

**Not explained:** T3a is 15 ms higher than at `482e40c0`. The A/B of §6.2 shows this session's changes did not cause it; what is left is the nine commits of the previous revision, or the difference in machine load (quiet machine then; Finder at 70 % now). It has not been separated.

What moved T1 from 74 to 40 MB (each step with its own before/after run in `docs/plan/v6/handoffs/E-*.md`): the capture warm-up no longer keeps full-size pictures (E-12, 100 → 51 MB), the system font is memory-mapped (−8 MB, E-13), a block allocator (−2 to −3 MB, E-14), thumbnails and shared buffers for the soak (E-17, E-18). What moved T2: threads 20 → 9, the accept thread no longer polls, no frame while idle.

---

## 9. Reference: the TypeScript/Electron app this replaces

From `docs/architect.md` §16, "`$TS` v1.1.0 measured": idle memory after start (macOS footprint) **≈ 240 MB**, idle CPU **0.1 %**, start to main window **≈ 1 s**, installer "Electron + Chromium". These are figures copied from the architecture document; **they were not re-measured in this session** and no Electron build was run here. The Rust app's 40 MB tray-idle footprint against 240 MB is therefore a comparison against a recorded figure, not a paired measurement.

---

## 10. Tests and the state of the build

### 10.1 Last full `cargo xtask ci` (HEAD `75e88410`, 2026-12-21; `logs/CI-final.txt`)

Exit **1**. Every gate before the e2e stage passed: `fmt`, `clippy -D warnings`, `orig-check`, `layers` (79 crates), `boundaries`, `contracts`, `duplicates`, `comments` (2,096 files), `ui-rule` (287), `settings-readers`, `resource-rules`, `i18n`, `status`, `fixtures`, clippy of the e2e build, and the desktop's lib/control/startup tests. The e2e stage ran **143 suites, 1,079 results**: sum of the `test result:` lines **1,057 passed, 56 failed, 14 ignored**. All 56 failures are in one suite, `layout_parity` (screenshot comparison of 155 screens), as one block with the message `not found: window "task-settings" at [805.0, 178.0, 950.0, 752.0]`.

The same two cases alone pass on the commit before this session (`8b1ea35a`: `2 passed; 0 failed`) and on HEAD (`2 passed; 0 failed`); the whole suite re-run on HEAD with `cargo xtask e2e --suite layout_parity` gave **`155 passed; 0 failed`** (`logs/CI-layout-parity-*.txt`). The cause of the first failure was **not identified**: the screenshot step could not find a window the app had opened, for 56 consecutive cases, which fits an interruption of the screen or the window server, but that was not confirmed. So: **no single `cargo xtask ci` run on HEAD has been fully green**, and `cargo test --workspace`, the last step of `ci`, never ran in that attempt (its own result is in §10.1b).

### 10.1b Workspace tests (`cargo test --workspace`, run separately on HEAD because `ci` never reached it)

| Run | Result | Evidence |
|---|---|---|
| 1, `cargo test --workspace` | stopped at the first failing test binary: `sx-feature-tools-data --test ocr_ui`, `select_region_recognizes_again_and_cancel_changes_nothing`: `assertion left == right failed, left: 1, right: 2` | `logs/CI-workspace-tests.txt` |
| 2, `cargo test --workspace --no-fail-fast` | **5,420 passed, 1 failed, 8 ignored** over 662 result lines (78 of them doc-tests). The one failure: `sharex-desktop --test wiring_thumbnail`, `control_the_open_file_action_opens_the_clicked_file_with_the_system`: `left: [] right: [Path("/p/Screenshots/pic_2.png")]`. `ocr_ui` passed this time. | `logs/CI-workspace-tests-nofailfast.txt` |

Both failures are **timing flakes, not caused by this session's code, as far as these repeats show**, but the second one is not proven:

- `ocr_ui` (whole file, 16 tests in parallel): fails in **3 of 30** runs on the commit before this session (`8b1ea35a`) and **2 of 30** on HEAD; the single test alone passes 3 of 3.
- `wiring_thumbnail`: **not reproduced** in 12 + 60 repeats on HEAD (72 passes) and 60 on `8b1ea35a` (60 passes). It failed once while the whole workspace was running. Its cause is not identified, and I have no base-commit failure for it, so "it is a flake that already existed" is **not shown** for this one.

Neither test was changed. **Net: the full-suite state of HEAD is 1,057 + 5,420 passes, 56 + 1 failures that did not repeat (environment or flake), 14 + 8 ignored; no single run of the whole suite has been green.**

### 10.2 Known failing or ignored cases (they state the unmet targets)

| Case | State | Why |
|---|---|---|
| `a_window_covered_by_another_app_draws_no_frames` (`idle_frames`) | ignored, known FAIL | §5.3, card U-05 |
| `a_tray_only_app_holds_no_ui_object` (`ui_lifecycle`) | ignored, red by construction | eframe keeps the root window, so the gauge `live_ui_objects` reads 1, not 0; green only after design B (card U-19) |
| `an_idle_app_returns_to_its_start_footprint_and_draws_no_frame` (`idle_release`) | quiet-only, FAIL on the footprint half | +6.0 MB against 3 MB |
| editor-cycles soak case (`idle_release`) | FAIL | +114 MB against 5 MB |
| `a_toast_draws_frames_only_while_it_fades` | quiet-only | judges frame spacing in ms (33 ± 5); median 40 ms under load |

`apps/desktop/tests/e2e/E2E-REPORT.md` holds the result of every e2e case with its OS and date (updated by the 2026-12-21 runs).

---

## 11. What was **not** measured or is not established

| Item | Why not | Command / how to close |
|---|---|---|
| T1c / soak on a **release** build | `soak-35` needs the control channel (e2e build); no release script injects real captures | needs a script that injects hotkeys; none exists |
| T3e hotkey → overlay on HEAD | full-screen overlays on both displays; needs you away | `docs/plan/v6/rev5/evidence/P-05-run-script.sh <release binary> 10 <label>` (edit `SCR=` on line 11 first) |
| T3d | state absent from the current design | design B |
| T4c `.app` size | no bundle is built | needs the bundling card (Z6, R9–11) |
| Keychain read at start | measured with an empty `HOME` | one click of the owner per new binary |
| A paired comparison with Electron | no Electron build was run | `$TS` worktree |
| Retina display, Windows, Linux | one macOS machine, non-Retina | other machines |
| Quiet-machine numbers | N1: the machine was not quiet; Finder 68–80 % CPU | repeat with the machine idle |
| Power / energy | `top` power read 0 | `powermetrics` needs sudo |
| QoS-per-job prototype (U-06) | needs real captures with you away | `docs/plan/v6/rev6/QUESTIONS.md` §C |
| The anomalous `idle-window` run (181 MB, 13 s CPU) | not reproduced, cause unknown | re-run `idle-window` ×10 and read the runs one by one |
| The 10-run `idle-real` file | the harness writes results only at the end; run 10 died (`top: a header has no row under it`) and the nine finished runs were read by hand | ledger row N-33 (not fixed) |

---

## 12. Open work (what stands between this and the four targets)

The plan (`docs/plan/v7/plan_v6_rev5_remain.md`) decided at card I-01 (2026-12-21) to **enter Phase 3, "design B"**: replace eframe's loop with an own window loop so that nothing is created before it is needed. In the ledger (`docs/plan/v6/rev6/TASKS.md`, 156 rows: 63 + 60 + 33):

| State | Rows |
|---|---|
| DONE | 42 |
| PARTIAL | 33 |
| NOT STARTED | 52 |
| BLOCKED-BY | 22 |
| PARKED / NOT VERIFIED / DROPPED | 1 PARKED, 3 NOT VERIFIED, 3 DROPPED |

Phase 3 itself (cards U-13 to U-27 and U-31, plus the green of the live-UI-object case) is **NOT STARTED**: the first step is moving `ShellCore` out of `Shell`, then splitting `DesktopApp` (about 30 uses of the egui `Context`) into a part with no UI and a part with it, each step needing a parity run of about 14 window suites. `docs/plan/v6/rev6/HANDOFF.md` has the sizing and the first steps.

What design B is expected to change, and what is **not** expected to change (the plan's own estimates, not measurements):

| Target | What the plan expects from design B (estimates, not measurements) |
|---|---|
| T1 goal < 30 MB | −10 MB or more. The spike of the own loop (a throwaway program, not the app) read 13.6 MB at its start state. |
| T2 covered window | closed: each window is drawn on its own surface |
| T3a ≤ 200 ms | the spike measured start → tray at **151 ms p50** (10 runs; it missed its own 150 ms line by 1 ms) and a first frame 14.5 ms after the wake |
| T3e ≤ 150 ms | no estimate; the 101 ms flat delay before the hotkey is received (§6.3) is the first thing to explain |
| T4a ≤ 38 MB | the plan lists no gain from design B; it needs the owner decisions D3 / D13 |

---

## 13. How to reproduce the numbers

```sh
# release build of the commit to measure
cargo build --release -p sharex-desktop
# gate scenarios (empty HOME per start is done by the harness; nothing else must run a ShareX)
cargo xtask resource --scenario size         --runs 1  --bin target/release/sharex-desktop --commit <sha> --out out
cargo xtask resource --scenario start-silent --runs 10 --bin target/release/sharex-desktop --commit <sha> --out out
cargo xtask resource --scenario start-window --runs 10 --bin target/release/sharex-desktop --commit <sha> --out out
cargo xtask resource --scenario wake-main    --runs 10 --bin target/release/sharex-desktop --commit <sha> --out out
cargo xtask resource --scenario idle-window  --runs 3  --bin target/release/sharex-desktop --commit <sha> --out out
cargo xtask resource --scenario idle-real    --runs 3  --bin target/release/sharex-desktop --commit <sha> --out out   # 5 min per run
cargo xtask resource --check --out out        # hard gate / goal verdict per row
# e2e: frames while idle, soak, overlay
cargo xtask e2e --suite idle_frames
cargo xtask e2e --quiet --suite idle_release
```

The driver used for this report is `docs/plan/v6/rev6/evidence/I-01-run-script.sh <release bin> <commit> <out dir>`; the start A/B is `evidence/I-01-ab-start.sh`.

---

## 14. Questions for your review

1. **T1 at 40 MB with no margin.** Is a median of 40 MB (runs of 39–41, whole-MB reading) "met"? The plan says yes at the hard gate; a 1 MB change of any dependency flips it.
2. **T3e: 236 ms or 397.6 ms?** The two measurements of the same gate differ by 160 ms and were not reconciled. Which state is the one the owner means (tray with the main window hidden, or not)?
3. **T4a** is unreachable under the declined decisions D3 (`panic = "abort"`) and D13 (emoji table). Do you want them reopened, or the gate changed?
4. **Enter design B?** It is the only route to T3 and the T1 goal, and Phase 3 is large. The decision is recorded in `docs/plan/v6/handoffs/B0.md` §8 and can be vetoed (`docs/plan/v6/rev6/QUESTIONS.md` §A row 4).
5. The unexplained **T3a +15 ms** since 2026-12-19 and the **181 MB / 13 s anomalous `idle-window` run**: worth a dedicated repeat on a quiet machine before the numbers are quoted.
